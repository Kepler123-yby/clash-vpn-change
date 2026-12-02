mod config;
mod discovery;
mod failover;
mod maomaoyun;
mod mihomo;
mod profile;
mod regions;
mod selection;
mod verge;

use std::{env, ffi::OsString, path::PathBuf, process::ExitCode, time::Duration};

const USAGE: &str = "用法
  vpn-change [--client clash|maomaoyun] [--region HK,JP] [--interval <秒>]
             [--config <配置.json> | --controller <本机地址>]

默认使用 Clash。当前地区候选耗尽时，可通过 Linux Verge 托盘尝试其他订阅。
--client maomaoyun 使用猫猫云 Linux 桌面客户端，按倍率和延迟在当前订阅内选节点。
--controller 显式指定猫猫云的本机外部控制器（如客户端提供）。
--region 指定地区，多个代码用逗号隔开。默认不限地区。
--config 固定使用指定配置，--region 可覆盖文件中的地区。
--interval 指定两轮之间的等待时间，省略时只执行一轮。
HTTP 密钥可通过 MIHOMO_SECRET 提供。";

struct Options {
    path: Option<PathBuf>,
    region: Option<String>,
    interval: Option<Duration>,
    client: Client,
    controller: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Client {
    Clash,
    Maomaoyun,
}

enum Command {
    Help,
    Version,
    Run(Options),
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut path = None;
    let mut region = None;
    let mut interval = None;
    let mut client = None;
    let mut controller = None;
    while let Some(argument) = args.next() {
        match argument.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--config") if path.is_none() => {
                path = Some(PathBuf::from(value(&mut args, "--config")?));
            }
            Some("--client") if client.is_none() => {
                client = Some(match value(&mut args, "--client")?.to_str() {
                    Some("clash") => Client::Clash,
                    Some("maomaoyun") => Client::Maomaoyun,
                    _ => return Err("--client 必须是 clash 或 maomaoyun".into()),
                });
            }
            Some("--controller") if controller.is_none() => {
                controller = Some(
                    value(&mut args, "--controller")?
                        .into_string()
                        .map_err(|_| "--controller 必须是文本")?,
                );
            }
            Some("--region") if region.is_none() => {
                region = Some(
                    value(&mut args, "--region")?
                        .into_string()
                        .map_err(|_| "--region 必须是文本")?,
                );
            }
            Some("--interval") if interval.is_none() => {
                let seconds = value(&mut args, "--interval")?
                    .to_str()
                    .and_then(|s| s.parse().ok())
                    .filter(|seconds| (1..=86_400).contains(seconds))
                    .ok_or("--interval 必须介于 1 和 86400 秒之间")?;
                interval = Some(Duration::from_secs(seconds));
            }
            _ => return Err(format!("未知或重复的参数 {argument:?}")),
        }
    }
    let client = client.unwrap_or(Client::Clash);
    if controller.is_some() && (path.is_some() || client != Client::Maomaoyun) {
        return Err("--controller 仅用于未指定 --config 的猫猫云模式".into());
    }
    Ok(Command::Run(Options {
        path,
        region,
        interval,
        client,
        controller,
    }))
}

fn value(args: &mut impl Iterator<Item = OsString>, flag: &str) -> Result<OsString, String> {
    args.next().ok_or_else(|| format!("{flag} 缺少参数"))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match parse(env::args_os().skip(1)) {
        Ok(Command::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Run(options)) => run(options).await,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

async fn run(options: Options) -> ExitCode {
    let secret = match env::var("MIHOMO_SECRET") {
        Ok(secret) => Some(secret),
        Err(env::VarError::NotPresent) => None,
        Err(env::VarError::NotUnicode(_)) => {
            eprintln!("MIHOMO_SECRET 必须是文本");
            return ExitCode::from(2);
        }
    };
    let regions = options.region.as_deref();
    if let Some(value) = regions {
        if let Err(error) = config::cli_regions(value) {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    }
    let manual = if let Some(path) = options.path.as_deref() {
        match config::load(path, regions)
            .map_err(|e| e.to_string())
            .and_then(|mut config| {
                config.prefer_high_multiplier = options.client == Client::Maomaoyun;
                let api = mihomo::Mihomo::new(config.controller.clone(), secret.clone())
                    .map_err(|e| e.to_string())?;
                Ok((config, api))
            }) {
            Ok(pair) => Some(pair),
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(2);
            }
        }
    } else {
        None
    };
    let mut last_recovery_error = None;
    loop {
        let round = match (&manual, options.controller.as_deref()) {
            (Some((config, api)), _) => selection::run(api, config)
                .await
                .map_err(|e| failover::AutoError::Round(e.to_string())),
            (None, Some(address)) => maomaoyun_round(address, regions, secret.as_deref()).await,
            (None, None) if options.client == Client::Maomaoyun => {
                let regions = options.region.clone();
                tokio::task::spawn_blocking(move || maomaoyun::run(regions.as_deref()))
                    .await
                    .unwrap_or_else(|error| Err(failover::AutoError::Setup(error.to_string())))
            }
            (None, None) => failover::automatic(regions, secret.as_deref()).await,
        };
        if !matches!(&round, Err(failover::AutoError::Recovery(_))) {
            last_recovery_error = None;
        }
        let status = match round {
            Err(failover::AutoError::Recovery(error)) => {
                if last_recovery_error.as_ref() != Some(&error) {
                    eprintln!("{error}");
                    last_recovery_error = Some(error);
                }
                ExitCode::from(2)
            }
            Ok(message) => {
                println!("{message}");
                ExitCode::SUCCESS
            }
            Err(failover::AutoError::Setup(error)) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
            Err(failover::AutoError::Round(error)) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
        let Some(interval) = options.interval else {
            return status;
        };
        tokio::time::sleep(interval).await;
    }
}

async fn maomaoyun_round(
    address: &str,
    regions: Option<&str>,
    secret: Option<&str>,
) -> Result<String, failover::AutoError> {
    let endpoint = discovery::connect_at(address, secret).await?;
    let mut config = discovery::settings(&endpoint, regions, true).await?;
    config.prefer_high_multiplier = true;
    selection::run(&endpoint.api, &config)
        .await
        .map_err(|error| failover::AutoError::Round(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_with_just_region_and_interval() {
        let args = ["--region", "HK,JP", "--interval", "300"].map(OsString::from);
        let Ok(Command::Run(options)) = parse(args.into_iter()) else {
            panic!("region and interval should be enough to run");
        };
        assert_eq!(options.region.as_deref(), Some("HK,JP"));
        assert_eq!(options.interval, Some(Duration::from_secs(300)));
        assert!(options.path.is_none());
    }
}
