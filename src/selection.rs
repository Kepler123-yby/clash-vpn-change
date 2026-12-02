use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap, VecDeque},
    fmt,
    future::{ready, Future},
    time::Duration,
};
use tokio::{task::JoinSet, time::Instant};

use crate::{
    config::{is_name, Config, APPLY_BUDGET, PROFILE_LIMIT},
    mihomo::{ApiError, Group, Mihomo, Node},
    regions,
};

const KEEP_CURRENT_MS: u16 = 300;

pub enum RoundError {
    Incomplete(&'static str, String),
    Group(ApiError, String),
    NoWinner {
        report: String,
        no_match: bool,
        exhausted_node: Option<String>,
    },
    Switch(String, String),
}

impl RoundError {
    pub fn exhausted(&self) -> bool {
        self.original_node().is_some()
    }

    pub fn original_node(&self) -> Option<&str> {
        match self {
            Self::NoWinner { exhausted_node, .. } => exhausted_node.as_deref(),
            _ => None,
        }
    }
}

impl fmt::Display for RoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incomplete(reason, report) => write!(f, "{reason}，保留当前代理\n{report}"),
            Self::Group(error, report) => write!(f, "无法读取目标策略组（{error}）\n{report}"),
            Self::NoWinner {
                report, no_match, ..
            } => {
                let reason = if *no_match {
                    "无匹配节点"
                } else {
                    "无可用节点"
                };
                write!(f, "{reason}，保留当前代理\n{report}")
            }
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
    confirmed_failures: usize,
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
    multiplier: Option<f64>,
}

pub async fn run(api: &Mihomo, config: &Config) -> Result<String, RoundError> {
    let mut remaining = config.round_timeout;
    run_if(api, config, &mut remaining, ready(Ok(()))).await
}

pub async fn run_if(
    api: &Mihomo,
    config: &Config,
    remaining: &mut Duration,
    before_apply: impl Future<Output = Result<(), String>>,
) -> Result<String, RoundError> {
    let start = Instant::now();
    let cutoff = start + (*remaining).min(PROFILE_LIMIT);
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
    *remaining = remaining.saturating_sub(start.elapsed());
    let report = summary(config, &reports, start.elapsed());
    let winner = winner.map_err(|reason| RoundError::Incomplete(reason, report.clone()))?;
    let Some(winner) = winner else {
        let exhausted = reports
            .iter()
            .all(|r| r.discovered && r.matched == r.confirmed_failures);
        return Err(RoundError::NoWinner {
            report,
            no_match: exhausted && reports.iter().all(|r| r.matched == 0),
            exhausted_node: exhausted.then_some(group.now),
        });
    };

    match apply(api, config, &group.now, winner, before_apply).await {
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
        if !node.is_leaf() || !regions::matches(config, &node.name) {
            continue;
        }
        let membership = group_names.get(node.name.as_str()).copied().unwrap_or(0);
        if membership == 0 {
            report.record("节点不在目标策略组", 1);
            continue;
        }
        report.matched += 1;
        if !is_name(&node.name) {
            report.record("节点名称无效", 1);
        } else if membership > 1 {
            report.record("节点名称重复，无法唯一切换", 1);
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
) -> Result<Option<ResultEntry>, &'static str> {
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
    let mut current_candidate = false;
    let mut unfinished = false;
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
            let full_timeout = timeout == config.node_timeout;
            tasks.spawn(async move {
                let result = api
                    .delay(&provider, &candidate.name, &test_url, timeout)
                    .await;
                (candidate, result, full_timeout)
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
                        current_candidate |= nodes.iter().any(|n| n.name == group.now && n.is_leaf()
                            && regions::matches(config, &n.name));
                        let queue = candidates(config, &group_names, index, nodes, report);
                        if !queue.is_empty() {
                            queues.push_back(queue);
                        }
                    }
                    Err(error) => report.record(format!("读取订阅失败（{error}）"), 1),
                }
            }
            result = tasks.join_next(), if !tasks.is_empty() => {
                let Some(Ok((candidate, result, full_timeout))) = result else { continue };
                let report = &mut reports[candidate.provider];
                report.completed += 1;
                report.elapsed = start.elapsed();
                match result {
                    Ok(delay) => results.push((candidate, Some(delay))),
                    Err(error) => {
                        report.record(error.to_string(), 1);
                        if error.confirms_failure(full_timeout) {
                            results.push((candidate, None));
                        } else if !full_timeout && error.timed_out_or_unavailable() {
                            unfinished = true;
                        }
                    }
                }
            }
            () = tokio::time::sleep_until(cutoff) => break,
        }
    }
    for candidate in queues.into_iter().flatten() {
        unfinished = true;
        reports[candidate.provider].record("测速时限已到，尚未测速", 1);
        reports[candidate.provider].elapsed = start.elapsed();
    }
    for report in reports.iter_mut() {
        if report.elapsed.is_zero() {
            report.record("订阅未在测速时限内返回", 1);
            report.elapsed = start.elapsed();
        }
        if report.completed < report.attempted {
            unfinished = true;
            report.record(
                "测速时限已到，未返回结果",
                report.attempted - report.completed,
            );
            report.elapsed = start.elapsed();
        }
    }
    let mut available = Vec::new();
    let mut current_measured = false;
    for (candidate, delay) in results {
        let report = &mut reports[candidate.provider];
        if node_names[&candidate.name] > 1 {
            report.record("节点名称重复，无法唯一切换", 1);
            continue;
        }
        current_measured |= candidate.name == group.now;
        if let Some(delay) = delay {
            report.available += 1;
            let multiplier = if config.prefer_high_multiplier {
                config
                    .node_multipliers
                    .get(&candidate.name)
                    .copied()
                    .or_else(|| multiplier_in(&candidate.name))
            } else {
                None
            };
            available.push(ResultEntry {
                candidate,
                delay,
                multiplier,
            });
        } else {
            report.confirmed_failures += 1;
        }
    }
    if unfinished {
        return Err("测速预算已用尽，候选节点未测完");
    }
    if reports.iter().any(|r| !r.discovered)
        && group
            .all
            .iter()
            .any(|name| !node_names.contains_key(name) && regions::matches(config, name))
    {
        return Err("代理集合读取未完成，策略组内的地区候选未测完");
    }
    if !available.is_empty() && !current_measured && current_candidate {
        return Err("无法确认当前节点的测速结果");
    }
    if config.prefer_high_multiplier {
        return Ok(available.into_iter().min_by(|left, right| {
            compare_maomaoyun(
                (&left.candidate.name, left.delay, left.multiplier),
                (&right.candidate.name, right.delay, right.multiplier),
                Some(&group.now),
            )
        }));
    }
    Ok(available.into_iter().min_by_key(|entry| {
        let current = entry.candidate.name == group.now;
        (
            !(current && entry.delay <= KEEP_CURRENT_MS),
            entry.delay,
            !current,
            entry.candidate.provider,
        )
    }))
}

pub fn multiplier_in(name: &str) -> Option<f64> {
    name.split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '×' | '倍')))
        .find_map(|token| {
            let number = token
                .strip_suffix(['x', 'X', '×', '倍'])
                .or_else(|| token.strip_prefix(['x', 'X', '×']))?;
            if !number
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
            {
                return None;
            }
            number.parse::<f64>().ok().filter(|rate| rate.is_finite())
        })
}

pub fn compare_maomaoyun(
    (left_name, left_delay, left_multiplier): (&str, u16, Option<f64>),
    (right_name, right_delay, right_multiplier): (&str, u16, Option<f64>),
    current: Option<&str>,
) -> Ordering {
    let left_slow = left_delay > KEEP_CURRENT_MS;
    let right_slow = right_delay > KEEP_CURRENT_MS;
    let multiplier_order = || {
        right_multiplier
            .unwrap_or(-1.0)
            .total_cmp(&left_multiplier.unwrap_or(-1.0))
    };
    let current_order = (Some(left_name) != current).cmp(&(Some(right_name) != current));
    left_slow
        .cmp(&right_slow)
        .then_with(|| {
            if left_slow {
                left_delay.cmp(&right_delay).then_with(multiplier_order)
            } else {
                multiplier_order()
                    .then(current_order)
                    .then_with(|| left_delay.cmp(&right_delay))
            }
        })
        .then(current_order)
        .then_with(|| left_name.cmp(right_name))
}

async fn apply(
    api: &Mihomo,
    config: &Config,
    initial_node: &str,
    winner: ResultEntry,
    before_apply: impl Future<Output = Result<(), String>>,
) -> Result<String, String> {
    let deadline = Instant::now() + APPLY_BUDGET;
    let name = winner.candidate.name;
    let provider = &config.providers[winner.candidate.provider];
    let group = api
        .group(&config.group, budget(deadline, APPLY_BUDGET))
        .await
        .map_err(|error| error.to_string())?;
    if group.now != initial_node {
        return Err("当前节点在测速期间已变化，本轮停止".into());
    }
    let delay = winner.delay;
    let multiplier = if config.prefer_high_multiplier {
        match winner.multiplier {
            Some(rate) => format!("，{rate}×"),
            None => "，倍率未知".into(),
        }
    } else {
        String::new()
    };
    if group
        .all
        .iter()
        .filter(|candidate| **candidate == name)
        .count()
        != 1
    {
        return Err(format!("最优节点 {name:?} 在策略组中已失效或重名"));
    }
    before_apply.await?;
    if group.now == name {
        let reason = if config.prefer_high_multiplier && delay <= KEEP_CURRENT_MS {
            "在 300 ms 内且处于最优倍率档"
        } else if delay <= KEEP_CURRENT_MS {
            "处于 300 ms 保留范围内"
        } else {
            "没有更低延迟的可用节点"
        };
        return Ok(format!(
            "保留当前节点 {name:?}（订阅 {provider:?}，{delay} ms{multiplier}，{reason}）"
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
    let reason = if config.prefer_high_multiplier && delay <= KEEP_CURRENT_MS {
        "300 ms 内按倍率和延迟选优"
    } else {
        "延迟最低"
    };
    match actual {
        Ok(actual) if actual.now == name => Ok(format!(
            "从 {:?} 切到 {name:?}（订阅 {provider:?}，{delay} ms{multiplier}，{reason}）",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_match_outside_selected_group_is_not_a_candidate() {
        let config = crate::config::discovered(
            "http://127.0.0.1:9090".into(),
            "Proxy".into(),
            vec!["provider".into()],
            Some("JP"),
        )
        .unwrap_or_else(|error| panic!("{error}"));
        let mut report = ProviderReport::default();
        let queue = candidates(
            &config,
            &HashMap::from([("JP member", 1)]),
            0,
            vec![Node {
                name: "JP other".into(),
                kind: "Http".into(),
            }],
            &mut report,
        );
        assert!(queue.is_empty());
        assert_eq!(report.matched, 0);
    }
}
