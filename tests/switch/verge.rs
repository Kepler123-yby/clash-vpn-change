use super::{cli, Controller};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::{fs::PermissionsExt, process::CommandExt};
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

// Only the scratch busctl can be found on PATH. Its Event updates the running
// profile just as Verge does; each profile can expose a different controller.
struct Tray {
    root: PathBuf,
    yaml: PathBuf,
    process: Child,
}

fn address(controller: &Controller) -> String {
    let config: Value = serde_json::from_slice(&fs::read(&controller.path).unwrap()).unwrap();
    config["controller"]
        .as_str()
        .unwrap()
        .trim_start_matches("http://")
        .into()
}

fn layout(generation: i32, active: i32) -> Value {
    profile_layout(generation, active, active.max(2))
}

fn profile_layout(generation: i32, active: i32, count: i32) -> Value {
    let item = |id, label, children| {
        json!({
            "type": "(ia{sv}av)", "data": [id, label, children]
        })
    };
    let string = |value| json!({"type":"s", "data":value});
    let profiles: Vec<_> = (1..=count)
        .zip([
            "Subscription A",
            "Subscription B",
            "Subscription C",
            "Subscription D",
        ])
        .map(|(id, name)| {
            item(
                generation * 10 + id,
                json!({
                    "label": string(name), "toggle-type": string("checkmark"),
                    "toggle-state": {"type":"i", "data":i32::from(id == active)}
                }),
                json!([]),
            )
        })
        .collect();
    let menu = item(
        generation * 10,
        json!({"label":string("Profiles"), "children-display":string("submenu")}),
        json!(profiles),
    );
    json!({"type":"u(ia{sv}av)", "data":[generation, [0, {}, [menu]]]})
}

impl Tray {
    fn new(first: &Controller, second: &Controller, restored: &Controller) -> Self {
        let root = first.path.with_extension("verge");
        let data = root.join("io.github.clash-verge-rev.clash-verge-rev");
        fs::create_dir_all(&data).unwrap();
        let yaml = data.join("clash-verge.yaml");
        fs::write(&yaml, format!("external-controller: {}\n", address(first))).unwrap();
        for (id, controller) in [(1, restored), (2, second)] {
            fs::write(
                root.join(format!("address{id}")),
                format!("{}\n", address(controller)),
            )
            .unwrap();
        }
        for (generation, id) in [(1, 1), (2, 2), (3, 1)] {
            fs::write(
                root.join(format!("menu{generation}")),
                format!("{}\n", layout(generation, id)),
            )
            .unwrap();
        }
        fs::write(root.join("generation"), "1\n").unwrap();
        fs::write(root.join("events"), "").unwrap();
        let busctl = root.join("busctl");
        fs::write(&busctl, include_str!("busctl.sh")).unwrap();
        fs::set_permissions(busctl, fs::Permissions::from_mode(0o755)).unwrap();
        // The real adapter authenticates the tray owner's executable via /proc.
        let exe = root.join("clash-verge");
        std::os::unix::fs::symlink("/bin/sleep", &exe).unwrap();
        let process = Command::new(exe).arg0("sleep").arg("300").spawn().unwrap();
        Self {
            root,
            yaml,
            process,
        }
    }

    fn command(&self) -> Command {
        let mut command = cli();
        command
            .current_dir(&self.root)
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", &self.root)
            .env("XDG_DATA_HOME", &self.root)
            .env("XDG_STATE_HOME", &self.root)
            .env("PATH", &self.root)
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .env("MOCK_VERGE_PID", self.process.id().to_string())
            .env("MOCK_VERGE_CONFIG", &self.yaml)
            .env_remove("MIHOMO_SECRET")
            .args(["--region", "JP"]);
        command
    }

    fn events(&self) -> String {
        fs::read_to_string(self.root.join("events")).unwrap()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn log(output: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn wait_for(condition: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn exhausted_and_region_empty_profiles_both_try_the_next_subscription() {
    for (node, delay) in [("JP dead", None), ("US alive", Some(1))] {
        let first = Controller::start(&[("sourceA", &[(node, delay)])], "Old");
        let second = Controller::start(
            &[(
                "sourceB",
                &[("US faster", Some(1)), ("JP backup", Some(30))],
            )],
            "Other",
        );
        let tray = Tray::new(&first, &second, &first);
        let output = tray.command().output().unwrap();
        assert!(output.status.success(), "{}", log(&output));
        assert_eq!(tray.events(), "2\n");
        assert_eq!(*second.selected.lock().unwrap(), "JP backup");
        assert!(!first
            .requests()
            .iter()
            .chain(&second.requests())
            .any(|r| r.contains("US%20") && r.contains("healthcheck")));
    }
}

#[test]
fn all_subscriptions_failed_restores_original_profile_and_node() {
    let nodes = [("sourceA", &[("JP dead", None), ("Old", None)][..])];
    let first = Controller::start(&nodes, "Old");
    let second = Controller::start(&[("sourceB", &[("JP backup", None)])], "Other");
    let restored = Controller::start(&nodes, "Reset");
    let tray = Tray::new(&first, &second, &restored);
    let output = tray.command().output().unwrap();
    assert!(!output.status.success());
    assert_eq!(tray.events(), "2\n1\n", "{}", log(&output));
    assert_eq!(*restored.selected.lock().unwrap(), "Old");
    let requests = restored.requests();
    assert_eq!(
        &requests[requests.len() - 2..],
        ["PUT /proxies/Proxy", "GET /proxies/Proxy"]
    );
}

// Seventeen unresponsive nodes at concurrency eight take three 3-second waves.
#[test]
fn four_profiles_share_probe_time_but_a_slow_reload_does_not_spend_it() {
    let names: Vec<_> = (1..=17).map(|i| format!("JP {i}")).collect();
    let nodes: Vec<_> = names.iter().map(|s| (s.as_str(), None)).collect();
    let dead = || Controller::with_stalled_provider(&[("source", &nodes)], "Old", Some("source/*"));
    let first = dead();
    let second = dead();
    let third = dead();
    let fourth = dead();
    let tray = Tray::new(&first, &second, &first);
    for (id, controller) in [(3, &third), (4, &fourth)] {
        fs::write(
            tray.root.join(format!("address{id}")),
            format!("{}\n", address(controller)),
        )
        .unwrap();
    }
    for (generation, active) in [(1, 1), (2, 2), (3, 3), (4, 4), (5, 1)] {
        fs::write(
            tray.root.join(format!("menu{generation}")),
            format!("{}\n", profile_layout(generation, active, 4)),
        )
        .unwrap();
    }
    fs::write(tray.root.join("slow-reload"), "").unwrap();
    let output = tray.command().output().unwrap();
    assert!(!output.status.success(), "{}", log(&output));
    assert!(log(&output).contains("未测完"), "{}", log(&output));
    assert_eq!(tray.events(), "2\n3\n4\n1\n", "{}", log(&output));
    let requests = fourth.requests();
    let checks: Vec<_> = requests
        .iter()
        .filter(|r| r.contains("/healthcheck?"))
        .collect();
    assert!(
        !checks.is_empty() && checks.len() < nodes.len(),
        "{checks:?}"
    );
    assert!(checks.iter().all(|r| !r.contains("timeout=3000&")));
}

#[test]
fn a_single_profile_stops_after_its_ten_second_probe_window() {
    let names: Vec<_> = (1..=32).map(|i| format!("JP {i}")).collect();
    let nodes: Vec<_> = names.iter().map(|s| (s.as_str(), None)).collect();
    let first = Controller::with_stalled_provider(&[("source", &nodes)], "Old", Some("source/*"));
    let backup = Controller::start(&[("source", &[("JP backup", Some(1))])], "Old");
    let tray = Tray::new(&first, &backup, &first);
    let output = tray.command().output().unwrap();
    assert!(!output.status.success(), "{}", log(&output));
    assert!(
        log(&output).contains("未测完") && tray.events().is_empty(),
        "{}",
        log(&output)
    );
    let requests = first.requests();
    assert!(requests
        .iter()
        .any(|r| r.contains("/healthcheck?") && !r.contains("timeout=3000&")));
}

#[test]
fn healthy_current_subscription_is_kept() {
    let first = Controller::start(&[("sourceA", &[("JP current", Some(75))])], "Old");
    let second = Controller::start(&[("sourceB", &[("JP backup", Some(1))])], "Other");
    let tray = Tray::new(&first, &second, &first);
    let output = tray.command().output().unwrap();
    assert!(output.status.success(), "{}", log(&output));
    assert_eq!(*first.selected.lock().unwrap(), "JP current");
    assert!(tray.events().is_empty() && second.requests().is_empty());
}

#[test]
fn controller_errors_and_explicit_configs_never_rotate_the_profile() {
    for (error, explicit) in [
        (
            Some(("/providers/proxies/sourceA/JP%20dead/healthcheck", 401)),
            false,
        ),
        (Some(("/providers/proxies/sourceA", 503)), false),
        (None, true),
    ] {
        let first =
            Controller::with_response(&[("sourceA", &[("JP dead", None)])], "Old", None, error);
        let second = Controller::start(&[("sourceB", &[("JP backup", Some(1))])], "Other");
        let tray = Tray::new(&first, &second, &first);
        let mut command = tray.command();
        if explicit {
            command.arg("--config").arg(&first.path);
        }
        let output = command.output().unwrap();
        assert!(!output.status.success(), "{}", log(&output));
        assert!(
            tray.events().is_empty() && second.requests().is_empty(),
            "{}",
            log(&output)
        );
    }
}

#[test]
fn manual_profile_change_prevents_writing_an_old_probe_to_the_shared_controller() {
    let shared = Controller::start(&[("source", &[("JP shared", Some(20))])], "Old");
    let tray = Tray::new(&shared, &shared, &shared);
    // Both subscriptions expose the same address, group and node. After the
    // initial tray snapshot, the user switches profiles outside the CLI.
    fs::write(tray.root.join("manual-switch"), "").unwrap();
    let output = tray.command().output().unwrap();
    assert!(!output.status.success(), "{}", log(&output));
    let requests = shared.requests();
    assert!(requests
        .iter()
        .any(|r| r.contains("JP%20shared/healthcheck?")));
    assert!(!requests.iter().any(|r| r.starts_with("PUT ")));
    assert!(tray.events().is_empty());
}

#[test]
fn manual_selection_of_the_next_candidate_before_event_is_preserved() {
    let first = Controller::start(&[("sourceA", &[("JP failed", None)])], "Old");
    let backup = Controller::start(&[("sourceB", &[("JP backup", Some(8))])], "Other");
    let tray = Tray::new(&first, &backup, &first);
    fs::write(tray.root.join("manual-before-click"), "").unwrap();
    let result = tray.command().output().unwrap();
    assert!(!result.status.success(), "{}", log(&result));
    assert!(tray.events().is_empty(), "{}", log(&result));
    assert_eq!(
        fs::read_to_string(tray.root.join("generation")).unwrap(),
        "2\n"
    );
}

#[test]
fn manual_return_to_previous_trial_survives_exhaustion_and_next_activation() {
    for count in [3, 4] {
        let dead = Controller::start(&[("source", &[("JP failed", None)])], "Old");
        let tray = Tray::new(&dead, &dead, &dead);
        fs::write(tray.root.join("manual-return"), "").unwrap();
        fs::write(tray.root.join("address3"), format!("{}\n", address(&dead))).unwrap();
        for (generation, active) in [(1, 1), (2, 2), (3, 3), (4, 2), (5, 1)] {
            fs::write(
                tray.root.join(format!("menu{generation}")),
                format!("{}\n", profile_layout(generation, active, count)),
            )
            .unwrap();
        }
        let result = tray.command().output().unwrap();
        assert!(!result.status.success(), "{}", log(&result));
        assert_eq!(tray.events(), "2\n3\n", "{}", log(&result));
        assert!(!tray
            .root
            .join("clash-vpn-change/verge-recovery.json")
            .exists());
    }
}

#[test]
fn temporary_menu_error_after_activation_rechecks_the_same_subscription() {
    let first = Controller::start(&[("sourceA", &[("JP failed", None)])], "Old");
    let backup = Controller::start(&[("sourceB", &[("JP backup", Some(8))])], "Other");
    let tray = Tray::new(&first, &backup, &first);
    fs::write(tray.root.join("query-glitch"), "").unwrap();
    let result = tray.command().output().unwrap();
    assert!(result.status.success(), "{}", log(&result));
    assert_eq!(tray.events(), "2\n");
    assert_eq!(*backup.selected.lock().unwrap(), "JP backup");
}

#[test]
fn ambiguous_group_members_do_not_rotate_a_healthy_subscription() {
    let first = Controller::start(
        &[("sourceA", &[("JP same", Some(2)), ("JP same", Some(2))])],
        "Old",
    );
    let second = Controller::start(&[("sourceB", &[("JP backup", Some(1))])], "Other");
    let tray = Tray::new(&first, &second, &first);
    let output = tray.command().output().unwrap();
    assert!(!output.status.success(), "{}", log(&output));
    assert!(tray.events().is_empty() && second.requests().is_empty());
}

#[test]
fn interrupted_trial_recovers_unless_the_user_selected_a_third_profile() {
    for manual in [false, true] {
        let first = Controller::start(&[("sourceA", &[("JP saved", None)])], "JP saved");
        let second = Controller::with_stalled_provider(
            &[("sourceB", &[("JP backup", None)])],
            "Other",
            Some("sourceB"),
        );
        let restored = Controller::start(&[("sourceA", &[("JP saved", Some(10))])], "Reset");
        let tray = Tray::new(&first, &second, &restored);
        let mut trial = tray
            .command()
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let entered_trial = wait_for(|| {
            second
                .requests()
                .contains(&"GET /providers/proxies/sourceB".into())
        });
        let competing = tray.command().output().unwrap();
        let _ = trial.kill();
        let interrupted = trial.wait_with_output().unwrap();
        assert!(entered_trial, "{}", log(&interrupted));
        assert!(!competing.status.success(), "{}", log(&competing));
        assert_eq!(tray.events(), "2\n");

        let record = tray.root.join("clash-vpn-change/verge-recovery.json");
        fs::File::open(&record)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(40))
            .unwrap();
        if manual {
            fs::write(tray.root.join("menu2"), format!("{}\n", layout(4, 3))).unwrap();
        }
        let restarted = tray.command().output().unwrap();
        if manual {
            assert!(!restarted.status.success(), "{}", log(&restarted));
            assert_eq!(tray.events(), "2\n");
            assert!(restored.requests().is_empty());
        } else {
            assert!(restarted.status.success(), "{}", log(&restarted));
            assert_eq!(tray.events(), "2\n1\n");
            assert!(restored
                .requests()
                .windows(2)
                .any(|pair| pair == ["PUT /proxies/Proxy", "GET /proxies/Proxy"]));
            assert_eq!(*restored.selected.lock().unwrap(), "JP saved");
        }
        assert!(!record.exists());
    }
}

#[test]
fn interval_rediscovers_after_startup_failure_and_after_a_healthy_round() {
    let broken = Controller::with_response(
        &[("source", &[("JP old", None)])],
        "Old",
        None,
        Some(("/configs", 503)),
    );
    let first = Controller::start(&[("first", &[("JP first", Some(30))])], "Old");
    let next = Controller::start(&[("next", &[("JP next", Some(1))])], "Other");
    let tray = Tray::new(&broken, &next, &first);
    let mut child = tray
        .command()
        .args(["--interval", "1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let seen_initial_failure = wait_for(|| broken.requests().contains(&"GET /configs".into()));
    let load = |controller| {
        let tmp = tray.yaml.with_extension("tmp");
        fs::write(
            &tmp,
            format!("external-controller: {}\n", address(controller)),
        )
        .unwrap();
        fs::rename(tmp, &tray.yaml).unwrap();
    };
    load(&first);
    let recovered = wait_for(|| *first.selected.lock().unwrap() == "JP first");
    load(&next);
    let reloaded = recovered && wait_for(|| *next.selected.lock().unwrap() == "JP next");
    let _ = child.kill();
    let output = child.wait_with_output().unwrap();
    assert!(
        seen_initial_failure && recovered && reloaded,
        "{}",
        log(&output)
    );
    assert!(tray.events().is_empty());
}
