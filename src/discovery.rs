use crate::{
    config::{self, Config, Controller},
    mihomo::{ApiError, Mihomo, Provider},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, IsTerminal, Write},
    path::PathBuf,
};

#[derive(Deserialize)]
struct Version {
    version: String,
}
#[derive(Deserialize)]
struct Settings {
    mode: String,
}
#[derive(Deserialize)]
struct Rules {
    rules: Vec<Rule>,
}
#[derive(Deserialize)]
struct Rule {
    #[serde(rename = "type")]
    kind: String,
    proxy: String,
}
#[derive(Deserialize)]
struct Proxies {
    proxies: BTreeMap<String, Proxy>,
}
#[derive(Deserialize)]
struct Proxy {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    now: String,
    #[serde(default)]
    all: Vec<String>,
}
#[derive(Deserialize)]
struct Providers {
    providers: BTreeMap<String, Provider>,
}

async fn verify(api: &Mihomo) -> Result<(), ApiError> {
    let response: Version = api.inspect(&["version"]).await?;
    if response.version.trim().is_empty() {
        return Err(ApiError::Response("控制器未返回版本"));
    }
    Ok(())
}

pub struct Endpoint {
    address: String,
    pub api: Mihomo,
    pub verge: bool,
    maomaoyun: bool,
}

pub async fn connect_at(address: &str, secret: Option<&str>) -> Result<Endpoint, String> {
    let controller = config::controller(address).map_err(|error| error.to_string())?;
    let api =
        Mihomo::new(controller, secret.map(str::to_owned)).map_err(|error| error.to_string())?;
    verify(&api).await.map_err(|error| {
        format!("无法连接猫猫云控制器 {address}（{error}），请核对外部控制器和 MIHOMO_SECRET")
    })?;
    Ok(Endpoint {
        address: address.into(),
        api,
        verge: false,
        maomaoyun: true,
    })
}

pub async fn connect(secret: Option<&str>, verge_only: bool) -> Result<Endpoint, String> {
    let mut errors = Vec::new();
    let mut unauthorized = false;
    for candidate in crate::profile::candidates() {
        if verge_only && !candidate.verge {
            continue;
        }
        if candidate.fallback && unauthorized {
            break;
        }
        let address = candidate.address.as_str();
        let Ok(controller) = config::controller(address) else {
            errors.push("运行配置中的控制地址无效，请指定本机回环地址".into());
            continue;
        };
        let mut api = Mihomo::new(controller.clone(), None).map_err(|e| e.to_string())?;
        let mut result = verify(&api).await;
        if matches!(
            result,
            Err(ApiError::Http(reqwest::StatusCode::UNAUTHORIZED))
        ) && matches!(controller, Controller::Http(_))
        {
            if let Some(token) = secret
                .or(Some(candidate.secret.as_str()))
                .filter(|s| !s.is_empty())
            {
                api = Mihomo::new(controller, Some(token.into())).map_err(|e| e.to_string())?;
                result = verify(&api).await;
            }
        }
        match result {
            Ok(()) => {
                return Ok(Endpoint {
                    address: address.into(),
                    api,
                    verge: candidate.verge,
                    maomaoyun: false,
                })
            }
            Err(ApiError::Http(reqwest::StatusCode::UNAUTHORIZED)) => {
                unauthorized = true;
                errors.push(format!(
                    "{address} 返回 HTTP 401，请核对控制器密钥和 MIHOMO_SECRET"
                ));
            }
            Err(e) => errors.push(format!("{address}（{e}）")),
        }
    }
    Err(format!(
        "未找到可用的 Mihomo 控制器。请启动 Clash 并启用本机控制接口，或用 --config 指定地址。{}",
        errors.join("；")
    ))
}

fn sources(name: &str, group: &Proxy, providers: &Providers) -> Vec<String> {
    let members: HashSet<_> = group.all.iter().map(String::as_str).collect();
    let mut covered = HashSet::new();
    let mut result = Vec::new();
    let matches =
        |node: &crate::mihomo::Node| members.contains(node.name.as_str()) && node.is_leaf();
    for (source, provider) in &providers.providers {
        if provider.vehicle.eq_ignore_ascii_case("compatible") {
            continue;
        }
        let names: Vec<_> = provider
            .proxies
            .iter()
            .filter(|n| matches(n))
            .map(|n| n.name.as_str())
            .collect();
        if !names.is_empty() {
            result.push(source.clone());
            covered.extend(names);
        }
    }
    for source in [name, "default"] {
        let Some(provider) = providers.providers.get(source) else {
            continue;
        };
        if provider.vehicle.eq_ignore_ascii_case("compatible")
            && provider
                .proxies
                .iter()
                .any(|n| matches(n) && !covered.contains(n.name.as_str()))
        {
            result.push(source.into());
            break;
        }
    }
    result
}

fn routed_group<'a>(
    mut route: &'a str,
    proxies: &'a Proxies,
    groups: &BTreeMap<String, Vec<String>>,
) -> Option<&'a str> {
    let mut visited = HashSet::new();
    let mut best = None;
    while visited.insert(route) {
        let Some(proxy) = proxies.proxies.get(route) else {
            break;
        };
        if proxy.kind != "Selector" {
            break;
        }
        if groups.contains_key(route) {
            best = Some(route);
        }
        route = &proxy.now;
    }
    best
}

fn state_file(address: &str, maomaoyun: bool) -> Result<PathBuf, String> {
    let root = env::var_os("XDG_STATE_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .ok_or("无法确定策略组记忆目录，请设置 XDG_STATE_HOME")?;
    let mut hash = DefaultHasher::new();
    address.hash(&mut hash);
    let prefix = if maomaoyun {
        "maomaoyun-group"
    } else {
        "group"
    };
    Ok(root
        // Keep previously saved selections available after the binary rename.
        .join("clash-vpn-change")
        .join(format!("{prefix}-{:016x}.json", hash.finish())))
}

fn choose(
    endpoint: &Endpoint,
    groups: &BTreeMap<String, Vec<String>>,
    unresolved_route: Option<&str>,
    interactive: bool,
) -> Result<String, String> {
    let choices: Vec<_> = groups.keys().collect();
    if unresolved_route.is_none() && choices.len() == 1 {
        return Ok(choices[0].clone());
    }
    if let Some(route) = unresolved_route {
        eprintln!("默认路由 {route:?} 下没有可直接测速的手动策略组。");
    }
    let address = endpoint.address.as_str();
    let file = state_file(address, endpoint.maomaoyun)?;
    if let Some((saved_address, group)) = fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<(String, String)>(&bytes).ok())
    {
        if saved_address == address && groups.contains_key(&group) {
            return Ok(group);
        }
    }
    if !interactive || !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(format!(
            "请选择策略组（{}）。请先在终端运行一次并选择，或用 --config 指定。",
            choices
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join("、")
        ));
    }
    eprintln!("请选择要测速和切换的策略组：");
    for (index, group) in choices.iter().enumerate() {
        eprintln!("  {}. {group}", index + 1);
    }
    eprint!("输入编号并回车：");
    let mut input = String::new();
    io::stderr()
        .flush()
        .and_then(|()| io::stdin().read_line(&mut input))
        .map_err(|e| e.to_string())?;
    let group = input
        .trim()
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_sub(1))
        .and_then(|n| choices.get(n))
        .ok_or("编号无效，请重新运行")?;
    let bytes = serde_json::to_vec(&(address, group)).map_err(|e| e.to_string())?;
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let parent = file.parent().ok_or("策略组记忆目录无效")?;
    fs::create_dir_all(parent)
        .and_then(|()| fs::write(&tmp, bytes))
        .and_then(|()| fs::rename(&tmp, &file))
        .map_err(|e| format!("无法保存策略组选择（{e}）"))?;
    Ok((*group).clone())
}

pub async fn settings(
    endpoint: &Endpoint,
    regions: Option<&str>,
    interactive: bool,
) -> Result<Config, String> {
    let address = &endpoint.address;
    let api = &endpoint.api;
    let settings: Settings = api
        .inspect(&["configs"])
        .await
        .map_err(|e| format!("无法读取 Mihomo 模式（{e}）"))?;
    let route = match settings.mode.to_ascii_lowercase().as_str() {
        "direct" => return Err("客户端正在直连模式下运行，请先切换到规则或全局模式".into()),
        "global" => Some("GLOBAL".into()),
        "rule" => {
            let rules: Rules = api
                .inspect(&["rules"])
                .await
                .map_err(|e| format!("无法读取路由规则（{e}）"))?;
            rules
                .rules
                .into_iter()
                .find(|r| {
                    r.kind.eq_ignore_ascii_case("match") || r.kind.eq_ignore_ascii_case("final")
                })
                .map(|r| r.proxy)
        }
        other => {
            return Err(format!(
                "无法识别运行模式 {other}，请用 --config 指定策略组"
            ))
        }
    };
    let proxies: Proxies = api
        .inspect(&["proxies"])
        .await
        .map_err(|e| format!("无法读取策略组（{e}）"))?;
    let providers: Providers = api
        .inspect(&["providers", "proxies"])
        .await
        .map_err(|e| format!("无法读取代理集合（{e}），请检查订阅是否已加载"))?;
    let mut groups = BTreeMap::new();
    for (name, proxy) in &proxies.proxies {
        if proxy.kind == "Selector" && (name != "GLOBAL" || route.as_deref() == Some("GLOBAL")) {
            let providers = sources(name, proxy, &providers);
            if !providers.is_empty() {
                groups.insert(name.clone(), providers);
            }
        }
    }
    if groups.is_empty() {
        return Err("没有含可测速节点的 select 策略组，请加载订阅并检查策略组成员".into());
    }
    let group = match route
        .as_deref()
        .and_then(|r| routed_group(r, &proxies, &groups))
    {
        Some(group) => group.to_string(),
        None => choose(endpoint, &groups, route.as_deref(), interactive)?,
    };
    let sources = groups.remove(&group).ok_or("已选策略组不存在")?;
    let config =
        config::discovered(address.clone(), group, sources, regions).map_err(|e| e.to_string())?;
    println!(
        "控制器 {address}　策略组 {}　代理集合 {}",
        config.group,
        config.providers.join("、")
    );
    Ok(config)
}
