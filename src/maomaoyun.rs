use crate::{
    config,
    failover::AutoError,
    regions,
    selection::{compare_maomaoyun, multiplier_in},
};
use serde::{de::DeserializeOwned, Deserialize};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    process::Command,
    task::Poll,
    thread,
    time::{Duration, Instant},
};

const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const ACTION: &str = "org.a11y.atspi.Action";
const SETTLE: Duration = Duration::from_millis(350);
const TEST_TIMEOUT: Duration = Duration::from_secs(8);
const TEST_POLL_INTERVAL: Duration = Duration::from_millis(60);
const MAX_PAGES: usize = 80;
const NODE_CHOOSER: &str = "节点选择";

type Object = (String, String);

#[derive(Deserialize)]
struct Reply<T> {
    data: (T,),
}

#[derive(Deserialize)]
struct Variant<T> {
    data: T,
}

fn call<T: DeserializeOwned>(
    bus: &str,
    peer: &str,
    path: &str,
    interface: &str,
    method: &str,
    arguments: &[&str],
) -> Result<T, String> {
    let output = Command::new("busctl")
        .args([
            bus,
            "--timeout=2s",
            "--json=short",
            "call",
            peer,
            path,
            interface,
            method,
        ])
        .args(arguments)
        .output()
        .map_err(|error| format!("无法运行 busctl（{error}）"))?;
    if !output.status.success() {
        return Err(format!("读取或操作猫猫云控件失败（{method}）"));
    }
    serde_json::from_slice::<Reply<T>>(&output.stdout)
        .map(|reply| reply.data.0)
        .map_err(|error| format!("无法解析无障碍响应（{method}：{error}）"))
}

struct Window {
    bus: String,
    peer: String,
}

struct Row {
    name: String,
    path: String,
    delay_path: String,
}

struct Probe<'a> {
    initial_path: &'a str,
    initial_label: String,
    saw_pending: bool,
}

impl<'a> Probe<'a> {
    fn new(initial_path: &'a str, initial_label: String) -> Self {
        Self {
            initial_path,
            initial_label,
            saw_pending: false,
        }
    }

    fn observe(&mut self, reading: Option<(&str, &str)>) -> Poll<Option<u16>> {
        let Some((path, label)) = reading else {
            self.saw_pending = true;
            return Poll::Pending;
        };
        let delay = measured_delay(label);
        if delay.is_none() && !matches!(label.trim(), "Timeout" | "超时" | "Error" | "失败") {
            self.saw_pending = true;
            return Poll::Pending;
        }
        // Cat removes the delay label while testing and can recreate it with the same value.
        if self.saw_pending || path != self.initial_path || label != self.initial_label {
            Poll::Ready(delay)
        } else {
            Poll::Pending
        }
    }
}

impl Window {
    fn connect() -> Result<Self, String> {
        let address: String = call(
            "--user",
            "org.a11y.Bus",
            "/org/a11y/bus",
            "org.a11y.Bus",
            "GetAddress",
            &[],
        )
        .map_err(|error| format!("无法连接桌面无障碍总线（{error}）"))?;
        let bus = format!("--address={address}");
        let children: Vec<Object> = call(
            &bus,
            "org.a11y.atspi.Registry",
            ROOT,
            ACCESSIBLE,
            "GetChildren",
            &[],
        )?;
        for (peer, root) in children {
            let name = call::<Variant<String>>(
                &bus,
                &peer,
                &root,
                "org.freedesktop.DBus.Properties",
                "Get",
                &["ss", ACCESSIBLE, "Name"],
            );
            if name.is_ok_and(|name| name.data == "cat.cloud") {
                return Ok(Self { bus, peer });
            }
        }
        Err("请打开已登录的猫猫云 Linux 窗口".into())
    }

    fn call<T: DeserializeOwned>(
        &self,
        path: &str,
        interface: &str,
        method: &str,
        arguments: &[&str],
    ) -> Result<T, String> {
        call(&self.bus, &self.peer, path, interface, method, arguments)
    }

    fn property<T: DeserializeOwned>(&self, path: &str, key: &str) -> Result<T, String> {
        self.call::<Variant<T>>(
            path,
            "org.freedesktop.DBus.Properties",
            "Get",
            &["ss", ACCESSIBLE, key],
        )
        .map(|variant| variant.data)
    }

    fn name(&self, path: &str) -> Result<String, String> {
        self.property(path, "Name")
    }

    fn children(&self, path: &str) -> Result<Vec<String>, String> {
        let children: Vec<Object> = self.call(path, ACCESSIBLE, "GetChildren", &[])?;
        Ok(children
            .into_iter()
            .filter_map(|(peer, path)| (peer == self.peer).then_some(path))
            .collect())
    }

    fn find(
        &self,
        root: &str,
        mut matches: impl FnMut(&str) -> Result<bool, String>,
    ) -> Result<Option<String>, String> {
        let mut queue = VecDeque::from([root.to_owned()]);
        for _ in 0..150 {
            let Some(path) = queue.pop_front() else {
                return Ok(None);
            };
            if matches(&path)? {
                return Ok(Some(path));
            }
            queue.extend(self.children(&path)?);
        }
        Err("未能定位猫猫云控件，请将客户端切回主页".into())
    }

    fn action(&self, path: &str, expected: &str) -> Result<Option<usize>, String> {
        let actions: Vec<[String; 3]> = self.call(path, ACTION, "GetActions", &[])?;
        for index in 0..actions.len() {
            let name: String = self.call(path, ACTION, "GetName", &["i", &index.to_string()])?;
            if name == expected {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    fn activate(&self, path: &str, index: usize) -> Result<(), String> {
        let accepted: bool = self.call(path, ACTION, "DoAction", &["i", &index.to_string()])?;
        if !accepted {
            return Err("猫猫云拒绝了控件操作".into());
        }
        Ok(())
    }

    fn tap(&self, path: &str) -> Result<(), String> {
        let index = self.action(path, "Tap")?.ok_or("猫猫云控件无法点击")?;
        self.activate(path, index)
    }

    fn home(&self) -> Result<(String, String), String> {
        let control = self
            .find(ROOT, |path| {
                Ok(self
                    .name(path)?
                    .strip_prefix(NODE_CHOOSER)
                    .is_some_and(|name| name.starts_with(char::is_whitespace)))
            })?
            .ok_or("请在已连接的猫猫云主页打开节点选择入口")?;
        let label = self.name(&control)?;
        let name = current_name(&label).ok_or("无法读取猫猫云当前节点")?;
        Ok((control, name))
    }

    fn dialog(&self) -> Result<Option<String>, String> {
        self.find(ROOT, |path| Ok(self.name(path)? == NODE_CHOOSER))?
            .map(|title| {
                self.property::<Object>(&title, "Parent")
                    .map(|(_, parent)| parent)
            })
            .transpose()
    }

    fn open(&self, control: &str) -> Result<String, String> {
        self.tap(control)?;
        thread::sleep(SETTLE);
        self.dialog()?
            .ok_or_else(|| "猫猫云未打开节点选择页".into())
    }

    fn close(&self, dialog: &str) -> Result<(), String> {
        let mut buttons = Vec::new();
        for path in self.children(dialog)? {
            let role: String = self.call(&path, ACCESSIBLE, "GetRoleName", &[])?;
            if role == "button" && self.name(&path)?.is_empty() {
                buttons.push(path);
            }
        }
        let [button] = buttons.as_slice() else {
            return Err("无法定位猫猫云节点页的关闭按钮".into());
        };
        self.tap(button)?;
        thread::sleep(SETTLE);
        Ok(())
    }

    fn viewport(&self, dialog: &str) -> Result<String, String> {
        let tab = self
            .find(dialog, |path| Ok(self.name(path)?.starts_with("猫猫云")))?
            .ok_or("猫猫云节点页未显示当前订阅")?;
        self.tap(&tab)?;
        thread::sleep(SETTLE);
        if let Some(scrollable) = self.find(dialog, |path| {
            Ok(self.action(path, "ScrollUp").unwrap_or(None).is_some()
                || self.action(path, "ScrollDown").unwrap_or(None).is_some())
        })? {
            return Ok(scrollable);
        }
        self.find(dialog, |path| {
            let children = self.children(path)?;
            Ok(children.iter().take(3).any(|child| {
                self.name(child)
                    .is_ok_and(|name| multiplier_in(&name).is_some())
            }))
        })?
        .ok_or_else(|| "无法读取猫猫云节点列表".into())
    }

    fn rows(&self, viewport: &str) -> Result<Vec<Row>, String> {
        let mut rows = Vec::new();
        for item in self.children(viewport)? {
            let Some(path) = self.find(&item, |path| {
                let name = self.name(path)?;
                if name.is_empty() {
                    return Ok(false);
                }
                let role: String = self.call(path, ACCESSIBLE, "GetRoleName", &[])?;
                Ok(role == "button")
            })?
            else {
                continue;
            };
            let name = node_name(&self.name(&path)?);
            if let [delay_path] = self.children(&path)?.as_slice() {
                rows.push(Row {
                    name,
                    path,
                    delay_path: delay_path.clone(),
                });
            }
        }
        Ok(rows)
    }

    // Flutter's ScrollUp action moves the list content up, exposing later rows.
    fn scroll(&self, viewport: &str, action: &str) -> Result<bool, String> {
        let Some(index) = self.action(viewport, action)? else {
            return Ok(false);
        };
        let before = self.children(viewport)?;
        self.activate(viewport, index)?;
        thread::sleep(SETTLE);
        if self.children(viewport)? == before && self.action(viewport, action)?.is_some() {
            return Err("猫猫云节点列表滚动未前进，本轮结束".into());
        }
        Ok(true)
    }

    fn top(&self, viewport: &str) -> Result<(), String> {
        for _ in 0..MAX_PAGES {
            if !self.scroll(viewport, "ScrollDown")? {
                return Ok(());
            }
        }
        Err("无法到达猫猫云节点列表顶部".into())
    }

    fn measure(
        &self,
        viewport: &str,
        codes: &HashSet<String>,
    ) -> Result<BTreeMap<String, Option<u16>>, String> {
        self.top(viewport)?;
        let mut results = BTreeMap::new();
        let mut paths = BTreeMap::new();
        for _ in 0..MAX_PAGES {
            let rows = self.rows(viewport)?;
            let mut candidates = BTreeMap::new();
            for row in &rows {
                if !regions::matches_codes(codes, &row.name) {
                    continue;
                }
                if let Some(previous) = paths.insert(row.name.clone(), row.path.clone()) {
                    if previous != row.path {
                        return Err("节点名重复，无法唯一选择".into());
                    }
                }
                if !results.contains_key(&row.name) {
                    candidates.insert(row.name.as_str(), row);
                }
            }
            if !candidates.is_empty() {
                eprintln!("猫猫云：正在测速本页 {} 个地区候选", candidates.len());
                let mut pending = Vec::new();
                for row in candidates.into_values() {
                    let probe = Probe::new(&row.delay_path, self.name(&row.delay_path)?);
                    self.tap(&row.delay_path)?;
                    pending.push((row, probe));
                }
                let deadline = Instant::now() + TEST_TIMEOUT;
                while !pending.is_empty() {
                    let mut next = Vec::new();
                    for (row, mut probe) in pending {
                        let reading = self.delay_reading(row)?;
                        match probe.observe(
                            reading
                                .as_ref()
                                .map(|(path, label)| (path.as_str(), label.as_str())),
                        ) {
                            Poll::Ready(delay) => {
                                results.insert(row.name.clone(), delay);
                            }
                            Poll::Pending => next.push((row, probe)),
                        }
                    }
                    if next.is_empty() {
                        break;
                    }
                    if Instant::now() >= deadline {
                        return Err(format!(
                            "猫猫云测速等待超时（{} 个候选未出结果），保留当前节点",
                            next.len()
                        ));
                    }
                    pending = next;
                    thread::sleep(TEST_POLL_INTERVAL);
                }
            }
            if !self.scroll(viewport, "ScrollUp")? {
                return Ok(results);
            }
        }
        Err("无法读完整个猫猫云节点列表，本轮结束".into())
    }

    fn delay_reading(&self, row: &Row) -> Result<Option<(String, String)>, String> {
        if node_name(&self.name(&row.path)?) != row.name {
            return Err("猫猫云节点列表在测速期间变化，本轮结束".into());
        }
        match self.children(&row.path)?.as_slice() {
            [] => Ok(None),
            [path] => Ok(Some((path.clone(), self.name(path)?))),
            _ => Err("猫猫云节点的延迟控件无法唯一定位".into()),
        }
    }

    fn choose(&self, dialog: &str, viewport: &str, winner: &str) -> Result<(), String> {
        self.top(viewport)?;
        for _ in 0..MAX_PAGES {
            let mut matches = self
                .rows(viewport)?
                .into_iter()
                .filter(|row| row.name == winner);
            if let Some(row) = matches.next() {
                if matches.next().is_some() {
                    return Err("节点名重复，无法唯一选择".into());
                }
                if self.dialog()?.as_deref() != Some(dialog)
                    || node_name(&self.name(&row.path)?) != winner
                {
                    return Err("猫猫云节点页在切换前变化，本轮结束".into());
                }
                return self.tap(&row.path);
            }
            if !self.scroll(viewport, "ScrollUp")? {
                break;
            }
        }
        Err("最优节点已离开猫猫云列表，本轮结束".into())
    }

    fn run(&self, codes: &HashSet<String>) -> Result<String, String> {
        if let Some(dialog) = self.dialog()? {
            self.close(&dialog)?;
        }
        let (control, current) = self.home()?;
        let dialog = self.open(&control)?;
        let measurements = self
            .viewport(&dialog)
            .and_then(|viewport| self.measure(&viewport, codes));
        let close = self.close(&dialog);
        let measurements = measurements?;
        close?;
        let winner = measurements
            .iter()
            .filter_map(|(name, delay)| Some((name.as_str(), (*delay)?, multiplier_in(name))))
            .min_by(|left, right| compare_maomaoyun(*left, *right, Some(&current)));
        let Some((winner, delay, multiplier)) = winner else {
            return Err("当前猫猫云订阅无符合地区且测通的节点，保留当前选择".into());
        };
        let rate = multiplier.map_or_else(|| "倍率未知".into(), |rate| format!("{rate}×"));
        let (control, actual) = self.home()?;
        if actual != current {
            return Err("猫猫云当前节点在测速期间已变化，本轮结束".into());
        }
        if winner == current {
            return Ok(format!(
                "保留猫猫云当前节点 {current:?}（{rate}，{delay} ms）"
            ));
        }

        let dialog = self.open(&control)?;
        let switched = self
            .viewport(&dialog)
            .and_then(|viewport| self.choose(&dialog, &viewport, winner));
        thread::sleep(SETTLE);
        if let Some(dialog) = self.dialog()? {
            self.close(&dialog)?;
        }
        switched?;
        let (_, actual) = self.home()?;
        if winner != actual {
            return Err(format!("猫猫云切换未确认，当前节点为 {actual:?}"));
        }
        Ok(format!(
            "猫猫云从 {current:?} 切到 {actual:?}（{rate}，{delay} ms）"
        ))
    }
}

fn measured_delay(label: &str) -> Option<u16> {
    label
        .trim()
        .strip_suffix("ms")?
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|delay| (1..u16::MAX).contains(delay))
}

fn normalize(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn current_name(label: &str) -> Option<String> {
    let normalized = normalize(label.strip_prefix(NODE_CHOOSER)?);
    let name = normalized.as_str();
    let name = match name.rsplit_once(' ') {
        Some((prefix, tail))
            if measured_delay(tail).is_some() || matches!(tail, "Timeout" | "--") =>
        {
            prefix
        }
        _ => name,
    };
    (!name.is_empty()).then(|| name.to_owned())
}

fn node_name(label: &str) -> String {
    // The row presents its proxy type on a separate line after the name.
    normalize(label.lines().next().unwrap_or_default())
}

pub fn run(regions: Option<&str>) -> Result<String, AutoError> {
    let codes = regions
        .map(config::cli_regions)
        .transpose()
        .map_err(|error| AutoError::Setup(error.to_string()))?
        .unwrap_or_default();
    Window::connect()?.run(&codes).map_err(AutoError::Round)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_latency_on_a_recreated_label_completes_the_probe() {
        let mut probe = Probe::new("/old", "128 ms".into());
        assert_eq!(probe.observe(Some(("/old", "128 ms"))), Poll::Pending);
        assert_eq!(
            probe.observe(Some(("/new", "128 ms"))),
            Poll::Ready(Some(128))
        );
    }

    #[test]
    fn waiting_and_timeout_are_distinct_even_with_the_same_label_path() {
        let mut probe = Probe::new("/old", "Timeout".into());
        assert_eq!(probe.observe(Some(("/old", "Timeout"))), Poll::Pending);
        assert_eq!(probe.observe(None), Poll::Pending);
        assert_eq!(probe.observe(Some(("/old", "Timeout"))), Poll::Ready(None));
    }

    #[test]
    fn desktop_labels_distinguish_nodes_that_share_a_prefix() {
        let home = current_name("节点选择\n0.5x 日本 JP - 1\n145ms");
        assert_eq!(home.as_deref(), Some("0.5x 日本 JP - 1"));
        assert_eq!(node_name("0.5x 日本 JP - 1\nAnyTLS"), "0.5x 日本 JP - 1");
        assert_ne!(node_name("0.5x 日本 JP - 1 Premium\nAnyTLS"), home.unwrap());
        assert_eq!(measured_delay("145 ms"), Some(145));
        assert_eq!(measured_delay("Timeout"), None);
    }
}
