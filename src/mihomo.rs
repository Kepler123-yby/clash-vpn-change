use crate::config::Controller;
use reqwest::{header, Client, RequestBuilder, StatusCode, Url};
use serde::{de::DeserializeOwned, Deserialize};
use std::{collections::HashMap, fmt, time::Duration};
use tokio::time::Instant;

#[derive(Clone)]
pub struct Mihomo {
    client: Client,
    base: Url,
}

#[derive(Deserialize)]
pub struct Group {
    #[serde(rename = "type")]
    kind: String,
    pub now: String,
    pub all: Vec<String>,
}

#[derive(Deserialize)]
pub struct Provider {
    #[serde(default, rename = "vehicleType")]
    pub vehicle: String,
    pub proxies: Vec<Node>,
}

#[derive(Deserialize)]
pub struct Node {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
}

impl Node {
    pub fn is_leaf(&self) -> bool {
        !matches!(
            self.kind.to_ascii_lowercase().as_str(),
            "direct"
                | "reject"
                | "rejectdrop"
                | "compatible"
                | "pass"
                | "selector"
                | "urltest"
                | "fallback"
                | "loadbalance"
                | "relay"
                | "dns"
        )
    }
}

#[derive(Deserialize)]
struct Delay {
    delay: u16,
}

#[derive(Deserialize)]
struct Health {
    extra: HashMap<String, TestState>,
}

#[derive(Deserialize)]
struct TestState {
    alive: bool,
    history: Vec<Delay>,
}

#[derive(Debug)]
pub enum ApiError {
    Timeout,
    Http(StatusCode),
    Transport(reqwest::Error),
    Response(&'static str),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout => write!(f, "请求超时"),
            Self::Http(status) => write!(f, "HTTP {}", status.as_u16()),
            Self::Transport(error) => write!(f, "控制 API 请求失败（{error}）"),
            Self::Response(reason) => f.write_str(reason),
        }
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else if let Some(status) = error.status() {
            Self::Http(status)
        } else if error.is_decode() {
            Self::Response("控制 API 响应格式无效")
        } else {
            Self::Transport(error.without_url())
        }
    }
}

impl Mihomo {
    pub fn new(controller: Controller, secret: Option<String>) -> Result<Self, ApiError> {
        let builder = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none());
        let (base, builder) = match controller {
            Controller::Http(url) => (url, builder),
            Controller::Unix(path) => {
                let origin = Url::parse("http://localhost")
                    .map_err(|_| ApiError::Response("本机 HTTP 请求地址无效"))?;
                (origin, builder.unix_socket(path))
            }
        };
        let mut headers = header::HeaderMap::new();
        if let Some(secret) = secret.filter(|secret| !secret.is_empty()) {
            let mut value = header::HeaderValue::from_str(&format!("Bearer {secret}"))
                .map_err(|_| ApiError::Response("MIHOMO_SECRET 含无效字符"))?;
            value.set_sensitive(true);
            headers.insert(header::AUTHORIZATION, value);
        }
        let client = builder.default_headers(headers).build()?;
        Ok(Self { client, base })
    }

    pub async fn inspect<T: DeserializeOwned>(&self, path: &[&str]) -> Result<T, ApiError> {
        self.get(self.client.get(self.url(path)?), Duration::from_secs(2))
            .await
    }

    pub async fn group(&self, name: &str, timeout: Duration) -> Result<Group, ApiError> {
        let request = self.client.get(self.url(&["proxies", name])?);
        let group: Group = self.get(request, timeout).await?;
        if group.kind != "Selector" {
            return Err(ApiError::Response("目标策略组必须是 select 类型"));
        }
        Ok(group)
    }

    pub async fn provider(&self, name: &str, timeout: Duration) -> Result<Vec<Node>, ApiError> {
        let request = self.client.get(self.url(&["providers", "proxies", name])?);
        let provider: Provider = self.get(request, timeout).await?;
        Ok(provider.proxies)
    }

    pub async fn delay(
        &self,
        provider: &str,
        node: &str,
        test_url: &str,
        timeout: Duration,
    ) -> Result<u16, ApiError> {
        let deadline = Instant::now() + timeout;
        let node_url = self.url(&["providers", "proxies", provider, node])?;
        let check_url = self.url(&["providers", "proxies", provider, node, "healthcheck"])?;
        let request = self.client.get(check_url).query(&[
            ("url", test_url),
            ("timeout", &timeout.as_millis().max(1).to_string()),
            ("expected", "200-299"),
        ]);
        let delay: Delay = self.get(request, timeout).await?;
        if delay.delay == 0 || delay.delay == u16::MAX {
            return Err(ApiError::Response("Mihomo 返回测速失败值"));
        }
        // Mihomo can return a latency even when the test URL failed its status check.
        let health: Health = self
            .get(
                self.client.get(node_url),
                deadline.saturating_duration_since(Instant::now()),
            )
            .await?;
        let verified = health.extra.get(test_url).is_some_and(|state| {
            state.alive
                && state
                    .history
                    .last()
                    .is_some_and(|last| last.delay == delay.delay)
        });
        if !verified {
            return Err(ApiError::Response("测速 URL 健康状态未通过或结果已更新"));
        }
        Ok(delay.delay)
    }

    pub async fn select(&self, group: &str, node: &str, timeout: Duration) -> Result<(), ApiError> {
        if timeout.is_zero() {
            return Err(ApiError::Timeout);
        }
        let request = self
            .client
            .put(self.url(&["proxies", group])?)
            .json(&serde_json::json!({"name": node}));
        let status = request.timeout(timeout).send().await?.status();
        if status != StatusCode::NO_CONTENT {
            return Err(ApiError::Http(status));
        }
        Ok(())
    }

    fn url(&self, path: &[&str]) -> Result<Url, ApiError> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::Response("控制 API 地址无效"))?
            .pop_if_empty()
            .extend(path.iter().copied());
        Ok(url)
    }

    async fn get<T: DeserializeOwned>(
        &self,
        request: RequestBuilder,
        timeout: Duration,
    ) -> Result<T, ApiError> {
        if timeout.is_zero() {
            return Err(ApiError::Timeout);
        }
        let response = request.timeout(timeout).send().await?;
        if response.status() != StatusCode::OK {
            return Err(ApiError::Http(response.status()));
        }
        Ok(response.json().await?)
    }
}
