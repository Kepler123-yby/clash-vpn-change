use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[cfg(target_os = "linux")]
#[path = "switch/verge.rs"]
mod verge;

// Release checks run the same fixtures against a binary extracted from the archive.
fn cli() -> Command {
    Command::new(
        std::env::var_os("CLASH_VPN_CHANGE_TEST_BINARY")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_vpn-change").into()),
    )
}

type Provider<'a> = (&'a str, &'a [(&'a str, Option<u16>)]);

struct Controller {
    path: PathBuf,
    selected: Arc<Mutex<String>>,
    requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Controller {
    fn start(providers: &[Provider<'_>], previous: &str) -> Self {
        Self::with_stalled_provider(providers, previous, None)
    }

    fn with_stalled_provider(
        providers: &[Provider<'_>],
        previous: &str,
        stalled_provider: Option<&str>,
    ) -> Self {
        Self::with_response(providers, previous, stalled_provider, None)
    }

    fn with_response(
        providers: &[Provider<'_>],
        previous: &str,
        stalled_provider: Option<&str>,
        error: Option<(&str, u16)>,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let path = std::env::temp_dir().join(format!(
            "scratch_vpn-change-{}-{}.json",
            std::process::id(),
            address.port()
        ));
        let mut replies = std::collections::HashMap::new();
        let mut all = Vec::new();
        let mut sources = serde_json::Map::new();
        for (provider, nodes) in providers {
            let proxies: Vec<_> = nodes
                .iter()
                .map(|(name, _)| json!({"name": name, "type": "Http"}))
                .collect();
            sources.insert(
                (*provider).into(),
                json!({"vehicleType": "HTTP", "proxies": proxies}),
            );
            replies.insert(
                format!("/providers/proxies/{provider}"),
                (200, json!({"name": provider, "proxies": proxies})),
            );
            for (node, delay) in *nodes {
                all.push(node.to_string());
                let encoded = node
                    .replace('%', "%25")
                    .replace(' ', "%20")
                    .replace('/', "%2F");
                let path = format!("/providers/proxies/{provider}/{encoded}");
                replies.insert(
                    format!("{path}/healthcheck"),
                    match delay {
                        // Zero represents a fast HTTP error that still produces a delay value.
                        Some(delay) => (200, json!({"delay": (*delay).max(1)})),
                        None => (504, json!({"message": "Timeout"})),
                    },
                );
                if let Some(delay) = delay {
                    replies.insert(
                        path,
                        (
                            200,
                            json!({
                                "name": node,
                                "extra": {"https://www.gstatic.com/generate_204": {
                                    "alive": *delay != 0,
                                    "history": [{"delay": delay}],
                                }},
                            }),
                        ),
                    );
                }
            }
        }
        if !all.iter().any(|node| node == previous) {
            all.push(previous.to_string());
        }

        replies.extend([
            ("/version".into(), (200, json!({"version": "mock"}))),
            ("/configs".into(), (200, json!({"mode": "rule"}))),
            (
                "/rules".into(),
                (200, json!({"rules": [{"type": "Match", "proxy": "Proxy"}]})),
            ),
            (
                "/proxies".into(),
                (
                    200,
                    json!({"proxies": {
                        "Proxy": {"type":"Selector", "now":previous, "all":all},
                        "Video": {"type":"Selector", "now":previous, "all":all}
                    }}),
                ),
            ),
            (
                "/providers/proxies".into(),
                (200, json!({"providers": sources})),
            ),
        ]);
        if let Some((route, status)) = error {
            replies.insert(route.to_owned(), (status, json!({"message": "failed"})));
        }

        let url = format!("http://{address}");
        fs::write(
            &path,
            json!({
                "controller": url,
                "group": "Proxy",
                "providers": providers.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            })
            .to_string(),
        )
        .unwrap();

        let selected = Arc::new(Mutex::new(previous.to_string()));
        let now = Arc::clone(&selected);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let worker_requests = Arc::clone(&requests);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let stalled_route = stalled_provider.map(|name| format!("/providers/proxies/{name}"));
        let worker = thread::spawn(move || {
            let mut stalled = Vec::new();
            while !worker_stop.load(Ordering::Relaxed) {
                let (mut stream, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Err(error) => panic!("accept failed: {error}"),
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(1)))
                    .unwrap();
                let (request, body) = read_request(&stream);
                worker_requests.lock().unwrap().push(request.clone());
                let (method, target) = request.split_once(' ').unwrap();
                let route = target.split('?').next().unwrap();
                if stalled_route.as_deref().is_some_and(|stalled| {
                    stalled == route
                        || (stalled
                            .strip_suffix('*')
                            .is_some_and(|prefix| route.starts_with(prefix))
                            && route.ends_with("/healthcheck"))
                }) {
                    stalled.push(stream);
                    continue;
                }
                let (status, body) = match (method, route) {
                    ("GET", "/proxies/Proxy") => (
                        200,
                        json!({"name": "Proxy", "type": "Selector", "all": all, "now": *now.lock().unwrap()}),
                    ),
                    ("PUT", "/proxies/Proxy") => {
                        *now.lock().unwrap() = body["name"].as_str().unwrap().to_string();
                        (204, Value::Null)
                    }
                    _ => replies
                        .get(route)
                        .cloned()
                        .unwrap_or((404, json!({"message": "Not found"}))),
                };
                let payload = if status == 204 {
                    String::new()
                } else {
                    body.to_string()
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
            }
        });

        Self {
            path,
            selected,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    fn run(&self, regions: &str) -> Output {
        cli()
            .arg("--config")
            .arg(&self.path)
            .args(["--region", regions])
            .env_remove("MIHOMO_SECRET")
            .output()
            .unwrap()
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }

    fn set_config(&self, key: &str, value: Value) {
        let mut config: Value = serde_json::from_slice(&fs::read(&self.path).unwrap()).unwrap();
        config[key] = value;
        fs::write(&self.path, config.to_string()).unwrap();
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            worker.join().unwrap();
        }
        let _ = fs::remove_file(&self.path);
    }
}

fn read_request(stream: &TcpStream) -> (String, Value) {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    let request = first.rsplit_once(' ').unwrap().0.to_string();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
            break;
        }
        if let Some(raw) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = raw.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    (
        request,
        serde_json::from_slice(&body).unwrap_or(Value::Null),
    )
}

#[test]
fn maomaoyun_prioritizes_higher_multiplier_only_within_the_latency_limit() {
    for (nodes, current, expected) in [
        (
            [("JP economy 1x", Some(60)), ("JP premium 2x", Some(180))],
            "JP economy 1x",
            "JP premium 2x",
        ),
        (
            [("JP economy 1x", Some(60)), ("JP premium 2x", Some(450))],
            "JP premium 2x",
            "JP economy 1x",
        ),
        (
            [("JP economy 1x", Some(400)), ("JP premium 2x", Some(450))],
            "JP premium 2x",
            "JP economy 1x",
        ),
        (
            [("JP economy 2X", Some(60)), ("JP premium 2x", Some(300))],
            "JP premium 2x",
            "JP premium 2x",
        ),
    ] {
        let controller = Controller::start(&[("one", &nodes)], current);
        let output = cli()
            .args(["--client", "maomaoyun", "--region", "JP", "--config"])
            .arg(&controller.path)
            .env_remove("MIHOMO_SECRET")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(*controller.selected.lock().unwrap(), expected);
    }
}

#[test]
fn maomaoyun_discovers_the_configured_controller_and_filters_regions_before_probing() {
    let controller = Controller::start(
        &[(
            "one",
            &[
                ("JP economy 1x", Some(260)),
                ("JP premium x2.5", Some(150)),
                ("JP mid 2.5x", Some(200)),
                ("US fast 9x", Some(1)),
            ],
        )],
        "Old",
    );
    let config: Value = serde_json::from_slice(&fs::read(&controller.path).unwrap()).unwrap();
    let output = cli()
        .args([
            "--client",
            "maomaoyun",
            "--controller",
            config["controller"].as_str().unwrap(),
            "--region",
            "JP",
        ])
        .env_remove("MIHOMO_SECRET")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(*controller.selected.lock().unwrap(), "JP premium x2.5");
    assert!(!controller
        .requests()
        .iter()
        .any(|request| request.contains("US%20fast")));
}

#[test]
fn maomaoyun_without_a_controller_uses_the_desktop_session() {
    let output = cli()
        .args(["--client", "maomaoyun"])
        .env_remove("MIHOMO_SECRET")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/vpn-change-test",
        )
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("无法连接桌面无障碍总线"));
}

#[test]
fn maomaoyun_uses_an_explicit_multiplier_for_an_unmarked_node() {
    let controller = Controller::start(
        &[(
            "one",
            &[("JP fast 1.5x", Some(50)), ("JP custom", Some(180))],
        )],
        "JP fast 1.5x",
    );
    controller.set_config("node_multipliers", json!({"JP custom": 2.5}));
    let output = cli()
        .args(["--client", "maomaoyun", "--region", "JP", "--config"])
        .arg(&controller.path)
        .env_remove("MIHOMO_SECRET")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(*controller.selected.lock().unwrap(), "JP custom");
}

#[test]
fn single_matching_node_must_pass_a_fresh_test() {
    let controller = Controller::start(
        &[("one", &[("JP down", None), ("US fast", Some(1))])],
        "Old",
    );

    let output = controller.run("JP");

    assert!(
        !output.status.success(),
        "expected a failing measurement to stop switching"
    );
    let requests = controller.requests();
    assert!(requests
        .iter()
        .any(|r| r.contains("JP%20down/healthcheck?")));
    assert!(!requests
        .iter()
        .any(|r| r.contains("US%20fast/healthcheck") || r.starts_with("PUT")));
    assert!(String::from_utf8_lossy(&output.stderr).contains("one"));
}

#[test]
fn compares_all_providers_and_verifies_the_winning_switch() {
    let controller = Controller::start(
        &[
            ("first", &[("HK slow", Some(380)), ("US fast", Some(1))]),
            ("second", &[("JP / fast", Some(30))]),
            ("broken", &[("JP down", None)]),
        ],
        "HK slow",
    );

    let output = controller.run("HK,JP");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("JP / fast") && stdout.contains("second") && stdout.contains("30 ms"));
    assert_eq!(*controller.selected.lock().unwrap(), "JP / fast");
    let requests = controller.requests();
    assert!(requests
        .iter()
        .any(|r| r.contains("HK%20slow/healthcheck?")));
    assert!(requests
        .iter()
        .any(|r| r.contains("JP%20%2F%20fast/healthcheck?")));
    assert!(!requests.iter().any(|r| r.contains("US%20fast/healthcheck")));
    assert_eq!(
        &requests[requests.len() - 2..],
        ["PUT /proxies/Proxy", "GET /proxies/Proxy"]
    );
}

#[test]
fn current_node_threshold_uses_fresh_region_matched_results() {
    for (current, other, keep) in [
        (Some(299), 10, true),
        (Some(300), 80, true),
        (Some(301), 300, false),
        (Some(401), 400, false),
        (Some(410), 410, true),
        (Some(500), 510, true),
        (None, 450, false),
    ] {
        let controller = Controller::start(
            &[
                ("first", &[("JP other", Some(other))]),
                ("second", &[("JP current", current)]),
            ],
            "JP current",
        );
        let output = controller.run("JP");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            controller.requests().iter().any(|r| r.starts_with("PUT ")),
            !keep,
            "current={current:?}, alternative={other}"
        );
    }
}

#[test]
fn control_error_measuring_current_does_not_trigger_a_switch() {
    let controller = Controller::with_response(
        &[("one", &[("JP current", Some(20)), ("JP other", Some(10))])],
        "JP current",
        None,
        Some(("/providers/proxies/one/JP%20current/healthcheck", 401)),
    );
    let output = controller.run("JP");
    assert!(!output.status.success());
    assert!(!controller.requests().iter().any(|r| r.starts_with("PUT ")));
}

#[test]
fn unfinished_candidates_at_deadline_do_not_apply_a_partial_winner() {
    let controller = Controller::with_stalled_provider(
        &[(
            "one",
            &[
                ("JP fast", Some(10)),
                ("JP pending", None),
                ("JP queued", Some(5)),
            ],
        )],
        "Old",
        Some("one/JP%20pending/healthcheck"),
    );
    controller.set_config("round_timeout_ms", json!(2000));
    controller.set_config("concurrency", json!(1));
    let output = controller.run("JP");
    assert!(
        !output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("未测完"));
    assert!(!controller.requests().iter().any(|r| r.starts_with("PUT ")));
}

#[test]
fn configured_long_timeout_is_capped_at_three_seconds() {
    let controller = Controller::start(&[("one", &[("JP current", Some(12))])], "JP current");
    controller.set_config("node_timeout_ms", json!(10_000));
    assert!(controller.run("JP").status.success());
    assert!(controller
        .requests()
        .iter()
        .any(|r| r.contains("healthcheck?") && r.contains("timeout=3000&")));
}

#[test]
fn empty_region_pool_does_not_probe_or_switch() {
    let controller = Controller::start(&[("one", &[("AUS relay", Some(1))])], "Old");
    let output = controller.run("US");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("无匹配节点"));
    assert!(!controller
        .requests()
        .iter()
        .any(|r| r.contains("healthcheck") || r.starts_with("PUT")));
}

#[test]
fn equal_results_use_provider_order_and_skip_an_unneeded_write() {
    let controller = Controller::start(
        &[
            ("first", &[("JP original", Some(30))]),
            ("second", &[("JP other", Some(30))]),
        ],
        "JP original",
    );

    let output = controller.run("JP");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("JP original"));
    assert!(!controller.requests().iter().any(|r| r.starts_with("PUT")));
}

#[test]
fn hanging_provider_does_not_block_probing_a_healthy_provider() {
    let controller = Controller::with_stalled_provider(
        &[("hanging", &[]), ("healthy", &[("JP good", Some(30))])],
        "Old",
        Some("hanging"),
    );
    controller.set_config("round_timeout_ms", json!(2000));

    let output = controller.run("JP");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("JP good"));
    assert!(controller
        .requests()
        .iter()
        .any(|request| request.starts_with("PUT")));
}

#[test]
fn unread_provider_with_a_known_unmeasured_group_member_preserves_selection() {
    let controller = Controller::with_stalled_provider(
        &[
            ("hanging", &[("JP pending", Some(5))]),
            ("healthy", &[("JP good", Some(30))]),
        ],
        "Old",
        Some("hanging"),
    );
    controller.set_config("round_timeout_ms", json!(2000));
    let output = controller.run("JP");
    assert!(
        !output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("未测完"));
    assert!(!controller.requests().iter().any(|r| r.starts_with("PUT ")));
}

#[test]
fn rejects_timeouts_that_mihomo_cannot_parse() {
    let controller = Controller::start(&[("one", &[("JP fast", Some(30))])], "Old");
    controller.set_config("node_timeout_ms", json!(32768));

    let output = controller.run("JP");

    assert_eq!(output.status.code(), Some(2));
    assert!(controller.requests().is_empty());
}

#[test]
fn literal_percent_encoding_cannot_measure_a_different_node() {
    let controller = Controller::start(
        &[("one", &[("JP%20fast", Some(1)), ("JP safer", Some(20))])],
        "Old",
    );

    let output = controller.run("JP");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("JP safer"));
    assert!(!controller
        .requests()
        .iter()
        .any(|request| request.contains("JP%2520fast")));
}

#[test]
fn latency_from_an_unhealthy_http_response_cannot_win() {
    let controller = Controller::start(
        &[("one", &[("JP error", Some(0)), ("JP good", Some(30))])],
        "Old",
    );

    let result = controller.run("JP");

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("JP good"));
}

#[test]
fn reads_selector_over_unix_control_socket() {
    use std::os::unix::net::UnixListener;
    use std::process::Stdio;
    let fixture = Controller::start(&[("one", &[])], "Old");
    let socket = fixture.path.with_extension("sock");
    let listener = UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    fixture.set_config("controller", json!(socket));
    let mut child = cli()
        .arg("--config")
        .arg(&fixture.path)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    while child.try_wait().unwrap().is_none() {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut first = String::new();
                BufReader::new(&stream).read_line(&mut first).unwrap();
                assert!(first.starts_with("GET /proxies/Proxy "));
                stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(1))
            }
            Err(error) => panic!("{error}"),
        }
    }
    let output = child.wait_with_output().unwrap();
    fs::remove_file(socket).unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("HTTP 401"));
}

#[test]
fn startup_discovers_controller_and_match_group_before_measuring() {
    let controller = Controller::start(
        &[
            ("one", &[("QZ mock slow", Some(80))]),
            ("two", &[("QZ mock fast", Some(12))]),
        ],
        "Old",
    );
    let root = controller.path.with_extension("xdg");
    let dir = root.join("mihomo");
    fs::create_dir_all(&dir).unwrap();
    let manual: Value = serde_json::from_slice(&fs::read(&controller.path).unwrap()).unwrap();
    let address = manual["controller"]
        .as_str()
        .unwrap()
        .trim_start_matches("http://");
    fs::write(dir.join("config.yaml"), format!("mixed-port: 7897\nexternal-controller-unix: '{}/absent.sock'\nexternal-controller: '{address}' # local API\n",root.display())).unwrap();
    let output = cli()
        .current_dir(&root)
        .env("XDG_CONFIG_HOME", &root)
        .env("XDG_DATA_HOME", &root)
        .env("XDG_STATE_HOME", &root)
        .env_remove("MIHOMO_SECRET")
        .args(["--region", "QZ"])
        .output()
        .unwrap();
    fs::remove_dir_all(&root).unwrap();
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{out} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        out.contains(address) && out.contains("Proxy") && out.contains("QZ mock fast"),
        "{out}"
    );
    let requests = controller.requests();
    assert!(requests.iter().any(|req| req == "GET /version"));
    assert!(requests.iter().any(|req| req == "PUT /proxies/Proxy"));
}
