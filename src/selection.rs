use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    fmt,
    time::Duration,
};
use tokio::{task::JoinSet, time::Instant};

use crate::{
    config::{is_name, Config, APPLY_BUDGET},
    mihomo::{ApiError, Group, Mihomo, Node},
    regions,
};

pub enum RoundError {
    Group(ApiError, String),
    NoMatch(String),
    NoAvailable(String),
    Switch(String, String),
}

impl fmt::Display for RoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Group(error, report) => write!(f, "无法读取目标策略组（{error}）\n{report}"),
            Self::NoMatch(report) => write!(f, "无匹配节点，保留当前代理\n{report}"),
            Self::NoAvailable(report) => write!(f, "无可用节点，保留当前代理\n{report}"),
            Self::Switch(reason, report) => write!(f, "未能确认切换（{reason}）\n{report}"),
        }
    }
}

#[derive(Default)]
struct ProviderReport {
    discovered: bool,
    matched: usize,
    attempted: usize,
    completed: usize,
    available: usize,
    elapsed: Duration,
    reasons: BTreeMap<String, usize>,
}

impl ProviderReport {
    fn record(&mut self, reason: impl Into<String>, count: usize) {
        if count > 0 {
            *self.reasons.entry(reason.into()).or_default() += count;
        }
    }
}

#[derive(Debug)]
struct Candidate {
    provider: usize,
    name: String,
}

struct ResultEntry {
    candidate: Candidate,
    delay: u16,
}

pub async fn run(api: &Mihomo, config: &Config) -> Result<String, RoundError> {
    let start = Instant::now();
    let deadline = start + config.round_timeout;
    let cutoff = deadline - APPLY_BUDGET;
    let discovery_timeout = budget(cutoff, config.node_timeout);
    let mut reports: Vec<_> = config
        .providers
        .iter()
        .map(|_| ProviderReport::default())
        .collect();
    let group = match api.group(&config.group, discovery_timeout).await {
        Ok(group) => group,
        Err(error) => {
            for report in &mut reports {
                report.record("目标策略组不可读，未尝试测速", 1);
            }
            return Err(RoundError::Group(
                error,
                summary(config, &reports, start.elapsed()),
            ));
        }
    };
    let winner = measure(api, config, &group, start, cutoff, &mut reports).await;
    let report = summary(config, &reports, start.elapsed());
    let Some(winner) = winner else {
        if reports
            .iter()
            .all(|report| report.discovered && report.matched == 0)
        {
            return Err(RoundError::NoMatch(report));
        }
        return Err(RoundError::NoAvailable(report));
    };

    match apply(api, config, winner, deadline).await {
        Ok(message) => Ok(format!("{message}\n{report}")),
        Err(error) => Err(RoundError::Switch(error, report)),
    }
}

fn candidates(
    config: &Config,
    group_names: &HashMap<&str, usize>,
    provider: usize,
    nodes: Vec<Node>,
    report: &mut ProviderReport,
) -> VecDeque<Candidate> {
    let mut queue = VecDeque::new();
    for node in nodes {
        if matches!(
            node.kind.as_str(),
            "Direct" | "DIRECT" | "Reject" | "REJECT" | "RejectDrop" | "Compatible" | "Pass"
        ) || !regions::matches(config, &node.name)
        {
            continue;
        }
        report.matched += 1;
        let membership = group_names.get(node.name.as_str()).copied().unwrap_or(0);
        if !is_name(&node.name) {
            report.record("节点名称无效", 1);
        } else if membership > 1 {
            report.record("节点名称重复，无法唯一切换", 1);
        } else if membership == 0 {
            report.record("节点不在目标策略组", 1);
        } else {
            queue.push_back(Candidate {
                provider,
                name: node.name,
            });
        }
    }
    queue
}

async fn measure(
    api: &Mihomo,
    config: &Config,
    group: &Group,
    start: Instant,
    cutoff: Instant,
    reports: &mut [ProviderReport],
) -> Option<ResultEntry> {
    let mut group_names = HashMap::new();
    for name in &group.all {
        *group_names.entry(name.as_str()).or_insert(0usize) += 1;
    }
    let mut providers = JoinSet::new();
    let timeout = budget(cutoff, config.node_timeout);
    for (index, name) in config.providers.iter().cloned().enumerate() {
        let api = api.clone();
        providers.spawn(async move { (index, api.provider(&name, timeout).await) });
    }
    let mut queues: VecDeque<VecDeque<Candidate>> = VecDeque::new();
    let mut node_names = HashMap::new();
    let mut tasks = JoinSet::new();
    let mut results = Vec::new();
    while Instant::now() < cutoff {
        while tasks.len() < config.concurrency && Instant::now() < cutoff {
            let Some(mut queue) = queues.pop_front() else {
                break;
            };
            let Some(candidate) = queue.pop_front() else {
                continue;
            };
            if !queue.is_empty() {
                queues.push_back(queue);
            }
            reports[candidate.provider].attempted += 1;
            let api = api.clone();
            let provider = config.providers[candidate.provider].clone();
            let test_url = config.test_url.clone();
            let timeout = budget(cutoff, config.node_timeout);
            tasks.spawn(async move {
                let result = api
                    .delay(&provider, &candidate.name, &test_url, timeout)
                    .await;
                (candidate, result)
            });
        }
        if providers.is_empty() && tasks.is_empty() {
            break;
        }
        tokio::select! {
            result = providers.join_next(), if !providers.is_empty() => {
                let Some(Ok((index, result))) = result else { continue };
                let report = &mut reports[index];
                report.elapsed = start.elapsed();
                match result {
                    Ok(nodes) => {
                        report.discovered = true;
                        for node in &nodes {
                            *node_names.entry(node.name.clone()).or_insert(0usize) += 1;
                        }
                        let queue = candidates(config, &group_names, index, nodes, report);
                        if !queue.is_empty() {
                            queues.push_back(queue);
                        }
                    }
                    Err(error) => report.record(format!("读取订阅失败（{error}）"), 1),
                }
            }
            result = tasks.join_next(), if !tasks.is_empty() => {
                let Some(Ok((candidate, result))) = result else { continue };
                let report = &mut reports[candidate.provider];
                report.completed += 1;
                report.elapsed = start.elapsed();
                match result {
                    Ok(delay) => results.push(ResultEntry { candidate, delay }),
                    Err(error) => report.record(error.to_string(), 1),
                }
            }
            () = tokio::time::sleep_until(cutoff) => break,
        }
    }
    for candidate in queues.into_iter().flatten() {
        reports[candidate.provider].record("测速时限已到，尚未测速", 1);
        reports[candidate.provider].elapsed = start.elapsed();
    }
    for report in reports.iter_mut() {
        if report.elapsed.is_zero() {
            report.record("订阅未在测速时限内返回", 1);
            report.elapsed = start.elapsed();
        }
        if report.completed < report.attempted {
            report.record(
                "测速时限已到，未返回结果",
                report.attempted - report.completed,
            );
            report.elapsed = start.elapsed();
        }
    }
    results
        .into_iter()
        .filter(|entry| {
            let report = &mut reports[entry.candidate.provider];
            if node_names[&entry.candidate.name] > 1 {
                report.record("节点名称重复，无法唯一切换", 1);
                false
            } else {
                report.available += 1;
                true
            }
        })
        .min_by_key(|entry| (entry.delay, entry.candidate.provider))
}

async fn apply(
    api: &Mihomo,
    config: &Config,
    winner: ResultEntry,
    deadline: Instant,
) -> Result<String, String> {
    let name = winner.candidate.name;
    let provider = &config.providers[winner.candidate.provider];
    let group = api
        .group(&config.group, budget(deadline, APPLY_BUDGET))
        .await
        .map_err(|error| error.to_string())?;
    let delay = winner.delay;
    if group
        .all
        .iter()
        .filter(|candidate| **candidate == name)
        .count()
        != 1
    {
        return Err(format!("最优节点 {name:?} 在策略组中已失效或重名"));
    }
    if group.now == name {
        return Ok(format!(
            "保留当前节点 {name:?}（订阅 {provider:?}，{delay} ms，延迟最低）"
        ));
    }
    let write = api
        .select(&config.group, &name, budget(deadline, APPLY_BUDGET / 2))
        .await;
    if let Err(ApiError::Http(status)) = write.as_ref() {
        return Err(format!("策略组拒绝切换（HTTP {}）", status.as_u16()));
    }
    let actual = api
        .group(&config.group, budget(deadline, APPLY_BUDGET))
        .await;
    match actual {
        Ok(actual) if actual.now == name => Ok(format!(
            "从 {:?} 切到 {name:?}（订阅 {provider:?}，{delay} ms，延迟最低）",
            group.now
        )),
        Ok(actual) => Err(format!("目标是 {name:?}，读回为 {:?}", actual.now)),
        Err(error) => Err(format!("设置后无法读回当前节点（{error}）")),
    }
}

fn budget(deadline: Instant, cap: Duration) -> Duration {
    deadline.saturating_duration_since(Instant::now()).min(cap)
}

fn summary(config: &Config, reports: &[ProviderReport], elapsed: Duration) -> String {
    let mut lines = Vec::new();
    for (name, report) in config.providers.iter().zip(reports) {
        let reasons = if report.reasons.is_empty() && report.matched == 0 {
            "，无匹配节点".into()
        } else if report.reasons.is_empty() {
            String::new()
        } else {
            format!(
                "，{}",
                report
                    .reasons
                    .iter()
                    .map(|(reason, count)| format!("{reason} × {count}"))
                    .collect::<Vec<_>>()
                    .join("、")
            )
        };
        lines.push(format!(
            "订阅 {name:?}：匹配 {}，尝试 {}，可用 {}，耗时 {} ms{reasons}",
            report.matched,
            report.attempted,
            report.available,
            report.elapsed.as_millis()
        ));
    }
    lines.push(format!("选优耗时 {} ms", elapsed.as_millis()));
    lines.join("\n")
}
