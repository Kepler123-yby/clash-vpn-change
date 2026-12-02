use reqwest::Url;
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fmt, fs,
    net::IpAddr,
    path::{Path, PathBuf},
    time::Duration,
};

const NODE_LIMIT_MS: u64 = 3000;
const ROUND_LIMIT_MS: u64 = 30_000;
pub const PROFILE_LIMIT: Duration = Duration::from_secs(10);
pub const APPLY_BUDGET: Duration = Duration::from_millis(1500);

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    controller: String,
    group: String,
    providers: Vec<String>,
    #[serde(default)]
    regions: Vec<String>,
    #[serde(default)]
    node_regions: HashMap<String, String>,
    #[serde(default)]
    node_multipliers: HashMap<String, f64>,
    test_url: Option<String>,
    node_timeout_ms: Option<u64>,
    round_timeout_ms: Option<u64>,
    concurrency: Option<usize>,
}

#[derive(Clone)]
pub enum Controller {
    Http(Url),
    Unix(PathBuf),
}

pub struct Config {
    pub controller: Controller,
    pub group: String,
    pub providers: Vec<String>,
    pub regions: HashSet<String>,
    pub node_regions: HashMap<String, String>,
    pub node_multipliers: HashMap<String, f64>,
    pub prefer_high_multiplier: bool,
    pub test_url: String,
    pub node_timeout: Duration,
    pub round_timeout: Duration,
    pub concurrency: usize,
}

pub enum ConfigError {
    Read(std::io::Error),
    Parse(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "无法读取配置（{error}）"),
            Self::Parse(error) => write!(f, "无法解析 JSON 配置（{error}）"),
            Self::Invalid(reason) => f.write_str(reason),
        }
    }
}

pub fn load(path: &Path, regions: Option<&str>) -> Result<Config, ConfigError> {
    let contents = fs::read(path).map_err(ConfigError::Read)?;
    validate(
        serde_json::from_slice(&contents).map_err(ConfigError::Parse)?,
        regions,
    )
}

pub fn discovered(
    controller: String,
    group: String,
    providers: Vec<String>,
    regions: Option<&str>,
) -> Result<Config, ConfigError> {
    validate(
        FileConfig {
            controller,
            group,
            providers,
            ..Default::default()
        },
        regions,
    )
}

pub fn controller(address: &str) -> Result<Controller, ConfigError> {
    if Path::new(address).is_absolute() {
        Ok(Controller::Unix(address.into()))
    } else {
        Url::parse(address)
            .ok()
            .filter(is_loopback_controller)
            .map(Controller::Http)
            .ok_or_else(|| invalid("controller 应为本机 HTTP 控制地址或 Unix 套接字的绝对路径"))
    }
}

fn validate(config: FileConfig, regions: Option<&str>) -> Result<Config, ConfigError> {
    let controller = controller(&config.controller)?;
    if !is_name(&config.group) {
        return Err(invalid("group 必须是有效的策略组名称"));
    }
    let mut unique = HashSet::new();
    if config.providers.is_empty()
        || config
            .providers
            .iter()
            .any(|name| !is_name(name) || !unique.insert(name))
    {
        return Err(invalid(
            "providers 必须包含至少一个订阅，名称有效且互不重复",
        ));
    }
    let regions = match regions {
        Some(value) => cli_regions(value)?,
        None => config
            .regions
            .iter()
            .map(|code| region_code(code))
            .collect::<Result<_, _>>()?,
    };
    let mut node_regions = HashMap::new();
    for (node, code) in config.node_regions {
        node_regions.insert(node, region_code(&code)?);
    }
    if config
        .node_multipliers
        .iter()
        .any(|(node, value)| !is_name(node) || !value.is_finite() || *value < 0.0)
    {
        return Err(invalid("node_multipliers 必须使用有效节点名和非负倍率"));
    }
    let test_url = config
        .test_url
        .unwrap_or_else(|| "https://www.gstatic.com/generate_204".into());
    if !Url::parse(&test_url).is_ok_and(|url| matches!(url.scheme(), "http" | "https")) {
        return Err(invalid("test_url 必须是 HTTP 或 HTTPS 地址"));
    }
    let node_timeout_ms = config.node_timeout_ms.unwrap_or(NODE_LIMIT_MS);
    let round_timeout_ms = config.round_timeout_ms.unwrap_or(ROUND_LIMIT_MS);
    let concurrency = config.concurrency.unwrap_or(8);
    if !(1..=i16::MAX as u64).contains(&node_timeout_ms) {
        return Err(invalid("node_timeout_ms 必须介于 1 和 32767 之间"));
    }
    if !(2000..=600_000).contains(&round_timeout_ms) {
        return Err(invalid("round_timeout_ms 必须介于 2000 和 600000 之间"));
    }
    if !(1..=64).contains(&concurrency) {
        return Err(invalid("concurrency 必须介于 1 和 64 之间"));
    }
    Ok(Config {
        controller,
        group: config.group,
        providers: config.providers,
        regions,
        node_regions,
        node_multipliers: config.node_multipliers,
        prefer_high_multiplier: false,
        test_url,
        node_timeout: Duration::from_millis(node_timeout_ms.min(NODE_LIMIT_MS)),
        round_timeout: Duration::from_millis(round_timeout_ms.min(ROUND_LIMIT_MS)),
        concurrency,
    })
}

fn is_loopback_controller(url: &Url) -> bool {
    url.scheme() == "http"
        && url.host_str().is_some_and(|host| {
            host == "localhost"
                || host
                    .trim_matches(['[', ']'])
                    .parse::<IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        })
        && url.path() == "/"
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

pub fn is_name(name: &str) -> bool {
    !matches!(name.trim(), "" | "." | "..")
        && !name.chars().any(char::is_control)
        && !name.as_bytes().windows(3).any(|bytes| {
            bytes[0] == b'%' && bytes[1].is_ascii_hexdigit() && bytes[2].is_ascii_hexdigit()
        })
}

pub fn cli_regions(value: &str) -> Result<HashSet<String>, ConfigError> {
    if value.trim().is_empty() {
        return Ok(HashSet::new());
    }
    value.split(',').map(region_code).collect()
}

fn region_code(code: &str) -> Result<String, ConfigError> {
    let code = code.trim();
    if code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        Ok(code.to_ascii_uppercase())
    } else {
        Err(invalid(format!(
            "地区代码应为两个字母，例如 JP，收到 {code:?}"
        )))
    }
}

fn invalid(reason: impl Into<String>) -> ConfigError {
    ConfigError::Invalid(reason.into())
}
