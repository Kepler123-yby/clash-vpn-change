use crate::{
    config::{is_name, Config, APPLY_BUDGET},
    discovery::{self, Endpoint},
    profile, selection,
    verge::{ActivationError, Click, Menu, Tray, RELOAD_WINDOW},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::ErrorKind,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::time::Instant;

// The record is written before a desktop action, so a killed process can
// recover on its next automatic run. It contains no profile URLs or secrets.
#[derive(Clone, Serialize, Deserialize)]
struct Recovery {
    original: String,
    group: String,
    node: String,
    from: String,
    target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    click: Option<Click>,
}

struct Transaction {
    _lock: File,
    record: PathBuf,
}

impl Transaction {
    fn lock(dir: &Path) -> Result<Option<Self>, String> {
        let path = dir.join("verge.lock");
        let record = dir.join("verge-recovery.json");
        let opened = fs::create_dir_all(dir).and_then(|()| {
            File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(&path)
        });
        let lock = match opened {
            Ok(file) => file,
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
                ) =>
            {
                // An existing read-only lock can still be flocked on Linux.
                // Only proceed without a lock if both state files are verifiably absent.
                match File::open(&path) {
                    Ok(file) => file,
                    Err(missing) if missing.kind() == ErrorKind::NotFound => {
                        if !record
                            .try_exists()
                            .map_err(|e| format!("无法检查订阅恢复记录（{e}）"))?
                        {
                            return Ok(None);
                        }
                        return Err("存在待恢复的订阅切换，请恢复状态目录的写权限".into());
                    }
                    Err(e) => return Err(format!("无法检查订阅锁（{e}）")),
                }
            }
            Err(e) => return Err(format!("无法打开订阅状态目录或锁（{e}）")),
        };
        lock.try_lock()
            .map_err(|e| format!("无法独占订阅切换，可能有另一轮正在运行（{e}）"))?;
        Ok(Some(Self {
            _lock: lock,
            record,
        }))
    }

    fn load(&self) -> Result<Option<Recovery>, String> {
        match fs::read(&self.record) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| format!("订阅恢复记录无效（{e}）")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("无法读取订阅恢复记录（{e}）")),
        }
    }

    fn save(&self, recovery: &Recovery) -> Result<(), String> {
        let bytes = serde_json::to_vec(recovery).map_err(|e| e.to_string())?;
        let tmp = self.record.with_extension("tmp");
        fs::write(&tmp, bytes)
            .and_then(|()| fs::rename(tmp, &self.record))
            .map_err(|e| format!("切换订阅需要可写的状态目录，无法保存恢复记录（{e}）"))
    }

    fn clear(&self) -> Result<(), String> {
        match fs::remove_file(&self.record) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("无法清除订阅恢复记录（{e}）")),
        }
    }

    fn preserve_manual_choice(&self) -> Result<String, String> {
        self.clear()?;
        Ok("检测到订阅已由其他操作修改，已保留手动选择".into())
    }

    fn deadline(&self) -> Result<Instant, String> {
        let modified = fs::metadata(&self.record)
            .and_then(|m| m.modified())
            .map_err(|e| format!("无法读取订阅恢复记录时间（{e}）"))?;
        Ok(Instant::now() + RELOAD_WINDOW.saturating_sub(modified.elapsed().unwrap_or_default()))
    }

    async fn restore(
        &self,
        tray: &Tray,
        r: &Recovery,
        secret: Option<&str>,
    ) -> Result<String, String> {
        let deadline = self.deadline()?;
        let current = tray
            .recovery_current(&r.from, &r.target, r.click.as_ref(), deadline)
            .await
            .map_err(|e| {
                format!(
                    "恢复待确认：原订阅 {:?}，目标订阅 {:?}；{e}",
                    r.original, r.target
                )
            })?;
        if current == r.target && r.from != r.target {
            // A later return to the old source is now a manual change, including
            // if the process stops again during node verification.
            let mut confirmed = r.clone();
            confirmed.from.clone_from(&confirmed.target);
            confirmed.click = None;
            self.save(&confirmed)?;
        }
        if current == r.original && r.target != r.original {
            self.clear()?;
            return Ok(format!(
                "原订阅 {:?} 当前已启用，保留其当前节点",
                r.original
            ));
        }
        if current != r.original {
            if current != r.from && current != r.target {
                return Err(self.preserve_manual_choice()?);
            }
            let mut intent = r.clone();
            intent.from.clone_from(&current);
            intent.target.clone_from(&r.original);
            match tray
                .activate(&current, &r.original, deadline, |click| {
                    intent.click = Some(click);
                    self.save(&intent)
                })
                .await
            {
                Ok(()) => {
                    intent.from.clone_from(&intent.target);
                    intent.click = None;
                    self.save(&intent)?;
                }
                Err(ActivationError::Changed) => return Err(self.preserve_manual_choice()?),
                Err(ActivationError::Failed(e)) => return Err(e),
            }
        }
        let endpoint = discovery::connect(secret, true).await?;
        let group = endpoint
            .api
            .group(&r.group, APPLY_BUDGET)
            .await
            .map_err(|e| e.to_string())?;
        if group.now != r.node {
            if group.all.iter().filter(|n| *n == &r.node).count() != 1 {
                self.clear()?;
                return Err(format!(
                    "已恢复订阅 {:?}，原节点 {:?} 已不在策略组中或名称重复",
                    r.original, r.node
                ));
            }
            require_current(tray, &r.original).await?;
            endpoint
                .api
                .select(&r.group, &r.node, APPLY_BUDGET)
                .await
                .map_err(|e| e.to_string())?;
            if endpoint
                .api
                .group(&r.group, APPLY_BUDGET)
                .await
                .map_err(|e| e.to_string())?
                .now
                != r.node
            {
                return Err("原节点设置后读回不一致".into());
            }
        }
        require_current(tray, &r.original).await?;
        self.clear()?;
        Ok(format!("已恢复原订阅 {:?} 和节点 {:?}", r.original, r.node))
    }
}

async fn require_current(tray: &Tray, name: &str) -> Result<(), String> {
    if tray.menu().await?.current != name {
        return Err("当前订阅在测速期间发生变化".into());
    }
    Ok(())
}

struct Trial<'a> {
    tray: Tray,
    transaction: Transaction,
    regions: Option<&'a str>,
    secret: Option<&'a str>,
}

impl Trial<'_> {
    // Only a confirmed exhausted round advances to another profile.
    async fn try_profile(
        &self,
        r: &Recovery,
        remaining: &mut Duration,
    ) -> Result<Option<String>, String> {
        let endpoint = discovery::connect(self.secret, true).await?;
        let cfg = discovery::settings(&endpoint, self.regions, false).await?;
        require_current(&self.tray, &r.target).await?;
        match selection::run_if(
            &endpoint.api,
            &cfg,
            remaining,
            require_current(&self.tray, &r.target),
        )
        .await
        {
            Ok(message) => {
                require_current(&self.tray, &r.target).await?;
                Ok(Some(message))
            }
            Err(e) if e.exhausted() => {
                eprintln!("订阅 {:?}：{e}", r.target);
                Ok(None)
            }
            Err(e) => Err(e.to_string()),
        }
    }

    async fn rotate(
        &self,
        menu: Menu,
        group: &str,
        node: &str,
        mut remaining: Duration,
    ) -> Result<String, String> {
        let mut r = Recovery {
            original: menu.current.clone(),
            group: group.into(),
            node: node.into(),
            from: menu.current.clone(),
            target: String::new(),
            click: None,
        };
        let mut reason = "所有订阅均无可用的指定地区节点".to_string();
        for name in menu.profiles.into_iter().filter(|n| n != &menu.current) {
            if remaining.as_millis() == 0 {
                reason = "整轮测速预算已用尽，剩余订阅未测完".into();
                break;
            }
            r.target = name;
            eprintln!("尝试从订阅 {:?} 切换到 {:?}", r.from, r.target);
            match self
                .tray
                .activate(
                    &r.from,
                    &r.target,
                    Instant::now() + RELOAD_WINDOW,
                    |click| {
                        let mut intent = r.clone();
                        intent.click = Some(click);
                        self.transaction.save(&intent)
                    },
                )
                .await
            {
                Err(ActivationError::Changed) => {
                    return Err(self.transaction.preserve_manual_choice()?)
                }
                Err(ActivationError::Failed(e)) => {
                    reason = e;
                    break;
                }
                Ok(()) => (),
            }
            // Once the switch is confirmed, a return to the preceding profile
            // belongs to the user. Only the confirmed target may be rolled back.
            r.from.clone_from(&r.target);
            if let Err(e) = self.transaction.save(&r) {
                let outcome = self
                    .transaction
                    .restore(&self.tray, &r, self.secret)
                    .await
                    .unwrap_or_else(|error| format!("恢复原选择未完成（{error}）"));
                return Err(format!("{e}；{outcome}"));
            }
            match self.try_profile(&r, &mut remaining).await {
                Ok(Some(message)) => {
                    self.transaction.clear()?;
                    return Ok(format!("已使用订阅 {:?}\n{message}", r.target));
                }
                Ok(None) => (),
                Err(e) => {
                    reason = format!("订阅 {:?} 检查未完成（{e}）", r.target);
                    break;
                }
            }
        }
        // Activation saves its intent after checking ownership, immediately
        // before Event. A rejected precondition never owns the new candidate.
        let Some(last_sent) = self.transaction.load()? else {
            return Err(reason);
        };
        let outcome = self
            .transaction
            .restore(&self.tray, &last_sent, self.secret)
            .await
            .unwrap_or_else(|e| format!("恢复原选择未完成（{e}）"));
        Err(format!("{reason}；{outcome}"))
    }
}

pub enum AutoError {
    Setup(String),
    Round(String),
    Recovery(String),
}

impl From<String> for AutoError {
    fn from(error: String) -> Self {
        Self::Setup(error)
    }
}

pub async fn automatic(regions: Option<&str>, secret: Option<&str>) -> Result<String, AutoError> {
    // Existing recovery records and locks must survive the binary rename.
    let dir =
        profile::directory("XDG_STATE_HOME", ".local/state").map(|p| p.join("clash-vpn-change"));
    if let Some(dir) = dir
        .as_ref()
        .filter(|p| p.join("verge-recovery.json").exists())
    {
        let tx = Transaction::lock(dir)?
            .ok_or_else(|| AutoError::Recovery("恢复订阅需要可写的状态目录".into()))?;
        if let Some(record) = tx.load()? {
            let tray = Tray::discover().await.map_err(AutoError::Recovery)?;
            let result = tx
                .restore(&tray, &record, secret)
                .await
                .map_err(AutoError::Recovery)?;
            eprintln!("上次切换中断，{result}");
        }
    }

    let endpoint = discovery::connect(secret, false).await?;
    if !endpoint.verge {
        let cfg = discovery::settings(&endpoint, regions, true).await?;
        return selection::run(&endpoint.api, &cfg)
            .await
            .map_err(|e| AutoError::Round(e.to_string()));
    }

    // The tray is optional for a healthy subscription. Snapshot its active
    // selection before measuring, and never rotate when its identity is unknown.
    let desktop = match Tray::discover().await {
        Ok(tray) => tray
            .initial_menu()
            .await
            .map_err(AutoError::Recovery)?
            .map(|menu| (tray, menu)),
        Err(reason) => Err(reason),
    };
    let transaction = match (&desktop, &dir) {
        (Ok((_, menu)), Some(dir)) if menu.profiles.len() > 1 => {
            let tx = Transaction::lock(dir)?;
            if let Some(tx) = &tx {
                if tx.load()?.is_some() {
                    return Err(AutoError::Round("存在待恢复的订阅切换，请重试".into()));
                }
            }
            tx
        }
        _ => None,
    };
    let endpoint = if desktop.is_ok() {
        // The active profile can change controller while the tray settles.
        discovery::connect(secret, true).await?
    } else {
        endpoint
    };
    let cfg = discovery::settings(&endpoint, regions, true).await?;
    desktop_round(&endpoint, &cfg, desktop, transaction, regions, secret)
        .await
        .map_err(AutoError::Round)
}

async fn desktop_round(
    endpoint: &Endpoint,
    cfg: &Config,
    desktop: Result<(Tray, Menu), String>,
    transaction: Option<Transaction>,
    regions: Option<&str>,
    secret: Option<&str>,
) -> Result<String, String> {
    let check_profile = async {
        if let Ok((tray, menu)) = &desktop {
            require_current(tray, &menu.current).await?;
        }
        Ok(())
    };
    let mut remaining = cfg.round_timeout;
    let error = match selection::run_if(&endpoint.api, cfg, &mut remaining, check_profile).await {
        Ok(message) => return Ok(message),
        Err(error) => error,
    };
    let Some(node) = error.original_node() else {
        return Err(error.to_string());
    };
    let (tray, menu) =
        desktop.map_err(|reason| format!("{error}\n无法切换 Verge 订阅（{reason}）"))?;
    if menu.profiles.len() < 2 {
        return Err(format!("{error}\nVerge 中没有其他可用订阅"));
    }
    let transaction = transaction
        .ok_or_else(|| format!("{error}\n切换订阅需要可写的状态目录，已保留当前订阅"))?;
    let group = endpoint
        .api
        .group(&cfg.group, APPLY_BUDGET)
        .await
        .map_err(|e| e.to_string())?;
    if group.now != node || !is_name(node) || group.all.iter().filter(|n| *n == node).count() != 1 {
        return Err(format!("{error}\n原节点已变化或无法唯一恢复，本轮停止"));
    }
    require_current(&tray, &menu.current).await?;
    eprintln!("订阅 {:?}：{error}", menu.current);
    Trial {
        tray,
        transaction,
        regions,
        secret,
    }
    .rotate(menu, &cfg.group, node, remaining)
    .await
}
