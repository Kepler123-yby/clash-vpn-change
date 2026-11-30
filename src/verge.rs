use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    process::Command,
    time::Duration,
};
use tokio::time::{sleep, Instant};

pub const RELOAD_WINDOW: Duration = Duration::from_secs(35);
const POLL: Duration = Duration::from_millis(250);
const CLICK_GAP: Duration = Duration::from_millis(500);

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUSMENU: &str = "com.canonical.dbusmenu";
// tray.profiles in the Clash Verge Rev 2.5 locale files.
const PROFILE_LABELS: &[&str] = &[
    "订阅",
    "訂閱",
    "Profiles",
    "Profile",
    "الملفات التعريفية",
    "Perfiles",
    "پروفایل‌ها",
    "Profil",
    "プロファイル",
    "프로필",
    "Профили",
    "Profiller",
    "Профильләр",
];

pub enum ActivationError {
    Changed,
    Failed(String),
}

impl From<String> for ActivationError {
    fn from(error: String) -> Self {
        Self::Failed(error)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Click {
    owner: String,
    item: i32,
}

pub struct Tray {
    owner: String,
    path: String,
}

pub struct Menu {
    pub current: String,
    pub profiles: Vec<String>,
}

struct Snapshot {
    checked: Vec<String>,
    profiles: Vec<String>,
    ids: HashMap<String, i32>,
}

impl Snapshot {
    fn current(&self) -> Result<&str, String> {
        match self.checked.as_slice() {
            [current] => Ok(current),
            _ => Err(format!(
                "无法确定当前订阅，实际勾选项 {:?}；请在 Verge 托盘选定一份订阅",
                self.checked
            )),
        }
    }

    fn into_menu(self) -> Result<Menu, String> {
        Ok(Menu {
            current: self.current()?.to_owned(),
            profiles: self.profiles,
        })
    }

    fn confirmed(
        &self,
        expected: &str,
        target: &str,
        clicked_id: i32,
    ) -> Result<bool, ActivationError> {
        if self
            .current()
            .is_ok_and(|current| current != expected && current != target)
        {
            return Err(ActivationError::Changed);
        }
        let Some(id) = self.ids.get(target) else {
            return Ok(false);
        };
        // GTK can toggle the clicked item immediately. Verge replaces the menu
        // after applying the config, giving the rebuilt target a new D-Bus ID.
        Ok(*id != clicked_id && self.current().is_ok_and(|current| current == target))
    }
}

#[derive(Deserialize)]
struct Reply<T> {
    data: T,
}

async fn busctl(args: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = Command::new("busctl");
    command
        .args(["--user", "--json=short", "--timeout=2s"])
        .args(args);
    let output = tokio::task::spawn_blocking(move || command.output())
        .await
        .map_err(|e| format!("托盘查询任务失败（{e}）"))?
        .map_err(|e| format!("无法启动 busctl，请检查 systemd 工具和桌面会话（{e}）"))?;
    if !output.status.success() {
        return Err(format!(
            "桌面 D-Bus 调用 {} 失败（{}）",
            args[4], output.status
        ));
    }
    Ok(output.stdout)
}

async fn query<T: DeserializeOwned>(args: &[&str]) -> Result<T, String> {
    let bytes = busctl(args).await?;
    serde_json::from_slice::<Reply<T>>(&bytes)
        .map(|r| r.data)
        .map_err(|e| format!("桌面 D-Bus 返回了无法识别的 {} 数据（{e}）", args[4]))
}

async fn verge_owner(service: &str) -> Option<String> {
    // Keep using the unique connection after identification, even if the
    // well-known name gets acquired by another process.
    let owner = if service.starts_with(':') {
        service.to_owned()
    } else {
        if !service.as_bytes().first()?.is_ascii_alphabetic() {
            return None;
        }
        let [name]: [String; 1] =
            query(&["call", DBUS, DBUS_PATH, DBUS, "GetNameOwner", "s", service])
                .await
                .ok()?;
        name
    };
    if !owner.starts_with(':') {
        return None;
    }
    let [pid]: [u32; 1] = query(&[
        "call",
        DBUS,
        DBUS_PATH,
        DBUS,
        "GetConnectionUnixProcessID",
        "s",
        &owner,
    ])
    .await
    .ok()?;
    let comm = fs::read_to_string(format!("/proc/{pid}/comm"));
    let exe = fs::read_link(format!("/proc/{pid}/exe"));
    (comm.is_ok_and(|s| s.trim_end() == "clash-verge")
        || exe.is_ok_and(|p| p.file_name().is_some_and(|n| n == "clash-verge")))
    .then_some(owner)
}

impl Tray {
    pub async fn discover() -> Result<Self, String> {
        if !cfg!(target_os = "linux") {
            return Err("Verge 订阅遍历需要 Linux 桌面托盘".into());
        }
        let items: Vec<String> = query(&[
            "get-property",
            WATCHER,
            "/StatusNotifierWatcher",
            WATCHER,
            "RegisteredStatusNotifierItems",
        ])
        .await?;
        let mut found: Option<Self> = None;
        for item in items {
            let slash = item.find('/').unwrap_or(item.len());
            let (service, item_path) = item.split_at(slash);
            let item_path = if item_path.is_empty() {
                "/StatusNotifierItem"
            } else {
                item_path
            };
            let Some(owner) = verge_owner(service).await else {
                continue;
            };
            let path: String = query(&[
                "get-property",
                &owner,
                item_path,
                "org.kde.StatusNotifierItem",
                "Menu",
            ])
            .await?;
            if !path.starts_with('/') || path == "/" {
                return Err("Verge 托盘未提供订阅菜单路径".into());
            }
            if let Some(ref previous) = found {
                if previous.owner == owner && previous.path == path {
                    continue;
                }
                return Err("发现多个 Clash Verge 托盘，无法确定目标".into());
            }
            found = Some(Self { owner, path });
        }
        found.ok_or_else(|| "当前桌面会话中找不到 Clash Verge 托盘".into())
    }

    async fn snapshot(&self) -> Result<Snapshot, String> {
        let bytes = busctl(&[
            "call",
            &self.owner,
            &self.path,
            DBUSMENU,
            "GetLayout",
            "iias",
            "0",
            "2",
            "6",
            "label",
            "children-display",
            "toggle-type",
            "toggle-state",
            "enabled",
            "visible",
        ])
        .await?;
        let layout =
            serde_json::from_slice(&bytes).map_err(|e| format!("托盘菜单数据无效（{e}）"))?;
        parse_layout(&layout)
    }

    pub async fn menu(&self) -> Result<Menu, String> {
        self.snapshot().await?.into_menu()
    }

    // A journal deadline is derived from its last durable change, so relaunching
    // observes the same outstanding click, even if the process exited before Event.
    async fn observe(
        &self,
        deadline: Instant,
        mut accept: impl FnMut(&Snapshot) -> bool,
    ) -> Result<Snapshot, String> {
        loop {
            let detail = match self.snapshot().await {
                Ok(snapshot) if accept(&snapshot) => return Ok(snapshot),
                Ok(snapshot) => match snapshot.current() {
                    Ok(_) => format!(
                        "正在等待托盘确认切换，实际勾选项 {:?}；请在 Verge 托盘选定一份订阅",
                        snapshot.checked
                    ),
                    Err(e) => e,
                },
                Err(e) => e,
            };
            if Instant::now() >= deadline {
                return Err(detail);
            }
            tokio::time::sleep_until((Instant::now() + POLL).min(deadline)).await;
        }
    }

    /// An unavailable tray still permits node selection inside one running config.
    /// A valid menu with ambiguous checkmarks needs to settle before any writes.
    pub async fn initial_menu(&self) -> Result<Result<Menu, String>, String> {
        match self.snapshot().await {
            Err(e) => Ok(Err(e)),
            Ok(s) if s.current().is_ok() => Ok(s.into_menu()),
            Ok(_) => self
                .observe(Instant::now() + RELOAD_WINDOW, |s| s.current().is_ok())
                .await?
                .into_menu()
                .map(Ok),
        }
    }

    pub async fn recovery_current(
        &self,
        from: &str,
        target: &str,
        click: Option<&Click>,
        deadline: Instant,
    ) -> Result<String, String> {
        // A 0.1.6 record has no clicked item ID. A checkmark can appear before
        // reload, even if both profiles expose an identically named node.
        let mut first_target_id = None;
        let observed = self
            .observe(deadline, |snapshot| {
                let id = snapshot.ids.get(target).copied();
                let baseline = click.map(|c| c.item).or(first_target_id);
                if first_target_id.is_none() {
                    first_target_id = id;
                }
                let Ok(current) = snapshot.current() else {
                    return false;
                };
                if from == target || (current != from && current != target) {
                    return true;
                }
                if current == from {
                    return Instant::now() >= deadline;
                }
                id.zip(baseline).is_some_and(|(now, old)| now != old)
                    || click.is_some_and(|c| self.owner != c.owner)
                    || (click.is_none() && Instant::now() >= deadline)
            })
            .await?;
        observed.current().map(str::to_owned)
    }

    pub async fn activate(
        &self,
        expected: &str,
        target: &str,
        menu_deadline: Instant,
        before_event: impl FnOnce(Click) -> Result<(), String>,
    ) -> Result<(), ActivationError> {
        // Wait even for the first click: a previous process or round may just
        // have submitted an Event. Resolve the item ID only after this wait.
        sleep(CLICK_GAP).await;
        let before = self.observe(menu_deadline, |s| s.current().is_ok()).await?;
        if before.current()? != expected {
            return Err(ActivationError::Changed);
        }
        if expected == target {
            return Ok(());
        }
        let clicked_id = *before
            .ids
            .get(target)
            .ok_or_else(|| "目标订阅已消失或被禁用".to_string())?;
        before_event(Click {
            owner: self.owner.clone(),
            item: clicked_id,
        })?;
        let deadline = Instant::now() + RELOAD_WINDOW;
        let sent = busctl(&[
            "call",
            &self.owner,
            &self.path,
            DBUSMENU,
            "Event",
            "isvu",
            &clicked_id.to_string(),
            "clicked",
            "i",
            "0",
            "0",
        ])
        .await;

        // Verge allows 30 seconds for a core reload, then rebuilds the tray.
        loop {
            // Bus errors after Event (including an Event reply timeout) cannot
            // establish that the click was rejected. Poll through the reload.
            let observation = self.snapshot().await;
            if let Ok(snapshot) = &observation {
                if snapshot.confirmed(expected, target, clicked_id)? {
                    return Ok(());
                }
            }
            if Instant::now() >= deadline {
                let detail = match observation {
                    Ok(snapshot) => format!(
                        "实际勾选项 {:?}；请在 Verge 托盘选定一份订阅",
                        snapshot.checked
                    ),
                    Err(e) => sent.err().unwrap_or(e),
                };
                return Err(format!("等待 Verge 托盘确认订阅切换超时 {detail}").into());
            }
            tokio::time::sleep_until((Instant::now() + POLL).min(deadline)).await;
        }
    }
}

#[derive(Deserialize)]
struct Node(i32, Properties, Vec<Reply<Node>>);

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Properties {
    label: Option<Reply<String>>,
    children_display: Option<Reply<String>>,
    toggle_type: Option<Reply<String>>,
    toggle_state: Option<Reply<i32>>,
    enabled: Option<Reply<bool>>,
    visible: Option<Reply<bool>>,
}

impl Properties {
    fn available(&self) -> bool {
        self.enabled.as_ref().is_none_or(|p| p.data) && self.visible.as_ref().is_none_or(|p| p.data)
    }
}

fn parse_layout(layout: &Value) -> Result<Snapshot, String> {
    let reply = Reply::<(u32, Node)>::deserialize(layout)
        .map_err(|e| format!("托盘菜单结构无效（{e}）"))?;
    let (_, Node(root, _, children)) = reply.data;
    if root != 0 {
        return Err("托盘未返回根菜单".into());
    }
    let mut submenus = children
        .into_iter()
        .map(|child| child.data)
        .filter(|Node(_, props, _)| {
            props
                .label
                .as_ref()
                .is_some_and(|p| PROFILE_LABELS.contains(&p.data.as_str()))
                && props
                    .children_display
                    .as_ref()
                    .is_some_and(|p| p.data == "submenu")
        });
    let Node(_, submenu, children) = submenus.next().ok_or("找不到 Verge 托盘的订阅子菜单")?;
    if submenus.next().is_some() || !submenu.available() {
        return Err("订阅子菜单不唯一或不可用".into());
    }

    let mut ids = HashMap::new();
    let mut profiles = Vec::new();
    let mut checked = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut seen_labels = HashSet::new();
    for child in children {
        let Node(id, props, nested) = child.data;
        let available = props.available();
        if id <= 0 || !seen_ids.insert(id) || !nested.is_empty() || props.children_display.is_some()
        {
            return Err("订阅菜单项标识重复或类型无效".into());
        }
        if !props
            .toggle_type
            .is_some_and(|p| matches!(p.data.as_str(), "radio" | "checkmark"))
        {
            return Err("无法确认订阅菜单项的类型".into());
        }
        let label = props.label.map(|p| p.data).ok_or("订阅项缺少名称")?;
        if label.trim().is_empty() || !seen_labels.insert(label.clone()) {
            return Err("订阅名称为空或重名，无法可靠切换".into());
        }
        match props.toggle_state.map(|p| p.data) {
            Some(0) => {}
            Some(1) if available => checked.push(label.clone()),
            _ => return Err("订阅勾选状态不唯一或无效".into()),
        }
        if available {
            ids.insert(label.clone(), id);
            profiles.push(label);
        }
    }
    Ok(Snapshot {
        checked,
        profiles,
        ids,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_layout;
    use serde_json::{json, Value};

    fn item(id: i32, label: &str, state: i32) -> Value {
        json!({"type":"(ia{sv}av)", "data":[id,{
            "label":{"type":"s","data":label},
            "toggle-type":{"type":"s","data":"checkmark"},
            "toggle-state":{"type":"i","data":state}
        },[]]})
    }

    fn submenu(id: i32, label: &str, children: Vec<Value>) -> Value {
        json!({"type":"(ia{sv}av)", "data":[id,{
            "label":{"type":"s","data":label},
            "children-display":{"type":"s","data":"submenu"}
        },children]})
    }

    fn layout(children: Vec<Value>) -> Value {
        json!({"type":"u(ia{sv}av)", "data":[42,[0,{},children]]})
    }

    #[test]
    fn waits_for_a_rebuilt_menu_and_tolerates_only_the_expected_transient_checks() {
        for (id, a, b, c, expected) in [
            (22, 1, 0, 0, Ok(false)),
            (22, 1, 1, 0, Ok(false)),
            (22, 0, 0, 0, Ok(false)),
            (22, 0, 1, 0, Ok(false)),
            (32, 0, 1, 0, Ok(true)),
            (32, 0, 1, 1, Ok(false)),
            (32, 0, 0, 1, Err(())),
        ] {
            let layout = layout(vec![submenu(
                20,
                "Profiles",
                vec![item(21, "A", a), item(id, "B", b), item(24, "C", c)],
            )]);
            let snapshot = parse_layout(&layout).unwrap();
            assert_eq!(snapshot.confirmed("A", "B", 22).map_err(|_| ()), expected);
        }
    }

    #[test]
    fn reads_only_active_profiles_from_the_localized_profiles_submenu() {
        let mut disabled = item(23, "停用", 0);
        disabled["data"][1]["enabled"] = json!({"type":"b","data":false});
        let menus = layout(vec![
            submenu(10, "节点", vec![item(11, "代理节点", 1)]),
            submenu(
                20,
                "訂閱",
                vec![item(21, "First", 1), item(22, "Second", 0), disabled],
            ),
        ]);
        let parsed = parse_layout(&menus).unwrap();
        assert_eq!(parsed.ids.get("Second"), Some(&22));
        let menu = parsed.into_menu().unwrap();
        assert_eq!(menu.current, "First");
        assert_eq!(menu.profiles, ["First", "Second"]);
    }

    #[test]
    fn rejects_ambiguous_or_unusable_profile_choices() {
        for choices in [
            vec![item(21, "A", 1), item(22, "A", 0)],
            vec![item(21, "A", 1), item(21, "B", 0)],
            vec![item(21, "A", 1), item(22, "B", 1)],
            vec![item(21, "A", 0), item(22, "B", 0)],
            vec![item(21, "A", -1), item(22, "B", 1)],
        ] {
            assert!(
                parse_layout(&layout(vec![submenu(20, "Profiles", choices)]))
                    .and_then(|snapshot| snapshot.into_menu())
                    .is_err()
            );
        }
        let mut disabled = item(21, "A", 1);
        disabled["data"][1]["enabled"] = json!({"type":"b","data":false});
        assert!(parse_layout(&layout(vec![submenu(20, "订阅", vec![disabled])])).is_err());
        assert!(parse_layout(&layout(vec![submenu(20, "节点", vec![item(21, "A", 1)])])).is_err());
        assert!(parse_layout(&layout(vec![
            submenu(20, "订阅", vec![item(21, "A", 1)]),
            submenu(30, "Profiles", vec![item(31, "B", 1)]),
        ]))
        .is_err());
    }
}
