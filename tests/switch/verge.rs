use super::{cli, Controller};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::{fs::PermissionsExt, process::CommandExt};
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

const BACKUP_HEALTHCHECK: &str = "/providers/proxies/source/JP%20backup/healthcheck";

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
    checked_layout(generation, &[active], count)
}

fn checked_layout(generation: i32, checked: &[i32], count: i32) -> Value {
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
                    "toggle-state": {"type":"i", "data":i32::from(checked.contains(&id))}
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

    fn record(&self) -> PathBuf {
        self.root.join("clash-vpn-change/verge-recovery.json")
    }

    fn legacy_record(&self, from: &str, target: &str, age: Duration) {
        let record = self.record();
        fs::create_dir_all(record.parent().unwrap()).unwrap();
        let saved = json!({"original":"Subscription A","group":"Proxy","node":"JP saved",
                           "from":from,"target":target});
        fs::write(&record, saved.to_string()).unwrap();
        fs::File::open(record)
            .unwrap()
            .set_modified(SystemTime::now() - age)
            .unwrap();
    }

    fn set_checks(&self, generation: i32, checked: &[i32]) {
        let menu = checked_layout(generation, checked, 3);
        let tmp = self.root.join("new-menu");
        fs::write(&tmp, format!("{menu}\n")).unwrap();
        fs::rename(tmp, self.root.join(format!("menu{generation}"))).unwrap();
    }

    fn start(&self) -> Child {
        self.command()
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    fn layout_reads(&self) -> usize {
        fs::read_to_string(self.root.join("layout-reads"))
            .unwrap_or_default()
            .lines()
            .count()
    }

    fn assert_two_spaced_events(&self) {
        let times: Vec<u64> = fs::read_to_string(self.root.join("event-times"))
            .unwrap_or_default()
            .lines()
            .map(|t| t.parse().unwrap())
            .collect();
        assert!(
            times.len() == 2 && times[1] - times[0] >= 500,
            "Event times {times:?}"
        );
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

fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

// Bound a one-shot command so a renewed 35-second wait fails promptly.
fn finish(mut child: Child) -> Output {
    if !wait_for(|| child.try_wait().unwrap().is_some()) {
        let _ = child.kill();
    }
    child.wait_with_output().unwrap()
}

fn fast_failure_controllers() -> (Controller, Controller, Controller) {
    let first = Controller::start(&[("source", &[("JP saved", None)])], "JP saved");
    let backup = Controller::with_response(
        &[("source", &[("JP backup", Some(1))])],
        "Other",
        None,
        Some((BACKUP_HEALTHCHECK, 503)),
    );
    let restored = Controller::start(&[("source", &[("JP saved", Some(1))])], "Reset");
    (first, backup, restored)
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
fn fast_503_on_trial_spaces_tray_events_and_restores_profile_and_node() {
    let (first, backup, restored) = fast_failure_controllers();
    let tray = Tray::new(&first, &backup, &restored);
    fs::write(tray.root.join("debounce"), "").unwrap();
    let result = finish(tray.start());
    tray.assert_two_spaced_events();
    assert!(
        !result.status.success() && log(&result).contains("503"),
        "{}",
        log(&result)
    );
    assert_eq!(tray.events(), "2\n1\n");
    assert_eq!(*restored.selected.lock().unwrap(), "JP saved");
    assert!(!tray.record().exists());
}

#[test]
fn interruption_on_either_side_of_rollback_event_restores_the_saved_node() {
    for after_event in [false, true] {
        let (first, backup, restored) = fast_failure_controllers();
        let tray = Tray::new(&first, &backup, &restored);
        let hold = tray.root.join("hold-rollback-confirmation");
        fs::write(&hold, "").unwrap();
        fs::write(tray.root.join("debounce"), "").unwrap();
        let mut child = tray.start();
        let reached = wait_for(|| {
            if after_event {
                tray.events() == "2\n1\n"
            } else {
                backup
                    .requests()
                    .iter()
                    .any(|r| r.contains(BACKUP_HEALTHCHECK))
            }
        });
        let _ = child.kill();
        let output = child.wait_with_output().unwrap();
        assert!(reached && tray.record().exists(), "{}", log(&output));
        assert_eq!(tray.events(), if after_event { "2\n1\n" } else { "2\n" });
        fs::remove_file(hold).unwrap();
        let restarted = finish(tray.start());
        assert!(restarted.status.success(), "{}", log(&restarted));
        assert_eq!(tray.events(), "2\n1\n");
        assert_eq!(*restored.selected.lock().unwrap(), "JP saved");
        assert!(!tray.record().exists());
        tray.assert_two_spaced_events();
    }
}

#[test]
fn third_profile_selected_during_rollback_cooldown_is_preserved() {
    let (first, backup, restored) = fast_failure_controllers();
    let tray = Tray::new(&first, &backup, &restored);
    tray.set_checks(2, &[2]);
    let child = tray.start();
    let checked = wait_for(|| {
        backup
            .requests()
            .iter()
            .any(|r| r.contains(BACKUP_HEALTHCHECK))
    });
    thread::sleep(Duration::from_millis(120));
    tray.set_checks(2, &[3]);
    let result = finish(child);
    assert!(checked && !result.status.success(), "{}", log(&result));
    assert_eq!(tray.events(), "2\n", "{}", log(&result));
    assert!(restored.requests().is_empty() && !tray.record().exists());
}

#[test]
fn fresh_legacy_record_waits_for_a_rebuilt_tray_even_if_the_shared_node_matches() {
    let saved = Controller::start(&[("source", &[("JP saved", Some(1))])], "JP saved");
    let tray = Tray::new(&saved, &saved, &saved);
    tray.legacy_record("Subscription B", "Subscription A", Duration::ZERO);
    fs::write(tray.root.join("count-layouts"), "").unwrap();
    let child = tray.start();
    let polled = wait_for(|| tray.layout_reads() >= 3);
    let stayed_pending = tray.record().exists() && tray.events().is_empty();
    fs::write(tray.root.join("generation"), "3\n").unwrap();
    let result = finish(child);
    assert!(polled && stayed_pending, "{}", log(&result));
    assert!(result.status.success(), "{}", log(&result));
    assert!(!tray.record().exists() && tray.events().is_empty());
    assert!(!saved.requests().iter().any(|r| r.starts_with("PUT ")));
}

#[test]
fn restarts_share_the_original_legacy_deadline_while_a_rollback_may_be_in_flight() {
    let (first, backup, restored) = fast_failure_controllers();
    let tray = Tray::new(&first, &backup, &restored);
    fs::write(tray.root.join("generation"), "2\n").unwrap();
    let seeded = Instant::now();
    tray.legacy_record("Subscription B", "Subscription A", Duration::from_secs(32));
    fs::write(tray.root.join("count-layouts"), "").unwrap();
    for _ in 0..2 {
        let mut child = tray.start();
        thread::sleep(Duration::from_millis(450));
        let _ = child.kill();
        let _ = child.wait().unwrap();
        assert!(tray.events().is_empty() && tray.record().exists());
    }
    assert!(tray.layout_reads() >= 2, "新进程未立即读取托盘");
    let restarted = finish(tray.start());
    assert!(restarted.status.success(), "{}", log(&restarted));
    assert!(seeded.elapsed() >= Duration::from_secs(3));
    assert_eq!(tray.events(), "1\n");
    assert_eq!(*restored.selected.lock().unwrap(), "JP saved");
    assert!(!tray.record().exists());
}

#[test]
fn recovery_polls_through_zero_and_double_checks_before_restoring() {
    let saved = Controller::start(&[("source", &[("JP saved", Some(1))])], "JP saved");
    let tray = Tray::new(&saved, &saved, &saved);
    tray.legacy_record("Subscription B", "Subscription A", Duration::ZERO);
    tray.set_checks(1, &[]);
    fs::write(tray.root.join("count-layouts"), "").unwrap();
    let child = tray.start();
    let saw_empty = wait_for(|| tray.layout_reads() >= 2);
    tray.set_checks(1, &[1, 2]);
    let prior = tray.layout_reads();
    let saw_both = wait_for(|| tray.layout_reads() >= prior + 2);
    fs::write(tray.root.join("generation"), "3\n").unwrap();
    let result = finish(child);
    assert!(
        saw_empty && saw_both && result.status.success(),
        "{}",
        log(&result)
    );
    assert!(tray.events().is_empty() && !tray.record().exists());
}

#[test]
fn startup_rediscovers_controller_after_double_check_resolves_to_another_profile() {
    let b = Controller::start(&[("source", &[("JP B", Some(1))])], "B previous");
    let a = Controller::start(&[("source", &[("JP A", Some(1))])], "A previous");
    let tray = Tray::new(&b, &b, &a);
    tray.set_checks(1, &[1, 2]);
    fs::write(tray.root.join("count-layouts"), "").unwrap();
    let child = tray.start();
    let pending = wait_for(|| tray.layout_reads() >= 2);
    fs::write(
        &tray.yaml,
        format!("external-controller: {}\n", address(&a)),
    )
    .unwrap();
    tray.set_checks(1, &[1]);
    let result = finish(child);
    assert!(pending && result.status.success(), "{}", log(&result));
    assert_eq!(*a.selected.lock().unwrap(), "JP A");
    assert!(!b.requests().iter().any(|r| r.starts_with("PUT ")));
    assert!(tray.events().is_empty());
}

#[test]
fn interval_reports_expired_ambiguous_checks_only_when_the_checked_set_changes() {
    let saved = Controller::start(&[("source", &[("JP saved", Some(1))])], "JP saved");
    let tray = Tray::new(&saved, &saved, &saved);
    tray.legacy_record("Subscription A", "Subscription B", Duration::from_secs(40));
    tray.set_checks(1, &[1, 2]);
    let path = tray.root.join("diagnostic");
    let mut child = tray
        .command()
        .args(["--interval", "1"])
        .stdout(Stdio::null())
        .stderr(fs::File::create(&path).unwrap())
        .spawn()
        .unwrap();
    let read = || fs::read_to_string(&path).unwrap();
    let started = wait_for(|| read().ends_with('\n'));
    let first = read();
    thread::sleep(Duration::from_millis(1250));
    let repeated = read();
    tray.set_checks(1, &[]);
    let changed = wait_for(|| read().len() > repeated.len());
    let second = read();
    thread::sleep(Duration::from_millis(1250));
    let _ = child.kill();
    let _ = child.wait().unwrap();
    assert!(started && changed, "{second}");
    assert_eq!(first, repeated);
    assert_eq!(second, read());
    assert!(
        first.matches("Subscription A").count() >= 2
            && first.matches("Subscription B").count() >= 2
            && first.contains("Verge"),
        "{first}"
    );
    let empty = &second[repeated.len()..];
    assert!(
        empty.contains("Subscription A")
            && empty.contains("Subscription B")
            && empty.contains("Verge"),
        "{empty}"
    );
    assert!(tray.record().exists() && tray.events().is_empty());
    assert!(!saved.requests().iter().any(|r| r.starts_with("PUT ")));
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

#[cfg(target_os = "linux")]
#[test]
fn read_only_state_allows_node_selection_and_stops_before_profile_rotation() {
    for delay in [Some(75), None] {
        let first = Controller::start(&[("sourceA", &[("JP current", delay)])], "Old");
        let second = Controller::start(&[("sourceB", &[("JP backup", Some(1))])], "Other");
        let tray = Tray::new(&first, &second, &first);
        let output = tray
            .command()
            .env("XDG_STATE_HOME", "/sys")
            .output()
            .unwrap();
        assert_eq!(output.status.success(), delay.is_some(), "{}", log(&output));
        if delay.is_some() {
            assert_eq!(*first.selected.lock().unwrap(), "JP current");
        } else {
            assert!(
                log(&output).contains("切换订阅需要可写的状态目录"),
                "{}",
                log(&output)
            );
            assert_eq!(*first.selected.lock().unwrap(), "Old");
        }
        assert!(first.requests().iter().any(|r| r.contains("/healthcheck?")));
        assert!(tray.events().is_empty() && second.requests().is_empty());
    }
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
