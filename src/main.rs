mod config;
mod mihomo;
mod regions;
mod selection;

use std::{env, ffi::OsString, path::PathBuf, process::ExitCode, time::Duration};

const USAGE: &str = "用法
  clash-vpn-change [--region HK,JP] [--interval <秒>] [--config <配置.json>]

默认通过 /tmp/verge/verge-mihomo.sock 使用「节点选择」。
--region 指定地区，多个代码用逗号隔开。默认不限地区。
--config 使用指定配置文件，--region 可覆盖文件中的地区。
--interval 指定两轮之间的等待时间，省略时只执行一轮。
如果控制端设置了 secret，通过 MIHOMO_SECRET 提供。";

struct Options {
    path: Option<PathBuf>,
    region: Option<String>,
    interval: Option<Duration>,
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
    while let Some(argument) = args.next() {
        match argument.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--config") if path.is_none() => {
                path = Some(PathBuf::from(value(&mut args, "--config")?));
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
    Ok(Command::Run(Options {
        path,
        region,
        interval,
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
            println!("clash-vpn-change {}", env!("CARGO_PKG_VERSION"));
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
    let config = match config::load(options.path.as_deref(), options.region.as_deref()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let secret = match env::var("MIHOMO_SECRET") {
        Ok(secret) => Some(secret),
        Err(env::VarError::NotPresent) => None,
        Err(env::VarError::NotUnicode(_)) => {
            eprintln!("MIHOMO_SECRET 必须是文本");
            return ExitCode::from(2);
        }
    };
    let api = match mihomo::Mihomo::new(config.controller.clone(), secret) {
        Ok(api) => api,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    loop {
        let status = match selection::run(&api, &config).await {
            Ok(message) => {
                println!("{message}");
                ExitCode::SUCCESS
            }
            Err(error) => {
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
        let cfg = config::load(options.path.as_deref(), options.region.as_deref())
            .unwrap_or_else(|error| panic!("{error}"));
        assert!(
            matches!(cfg.controller, config::Controller::Unix(path) if path == std::path::Path::new("/tmp/verge/verge-mihomo.sock"))
        );
        assert_eq!(cfg.group, "节点选择");
        assert_eq!(cfg.providers, ["节点选择"]);
        assert_eq!(cfg.regions, ["HK".to_owned(), "JP".to_owned()].into());
    }
}
