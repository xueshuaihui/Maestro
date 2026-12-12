//! TASK-I1.1-017 WP-E: live `--daemon` proof for the desktop bridge.
//!
//! This integration test starts the real desktop binary in its `--daemon` mode,
//! waits for its real publication, and drives the bridge. No mock daemon, no
//! in-memory health: every value is checked against the OS child and the
//! publication file, and every shutdown is checked against the real process.

use maestro_desktop::bridge::DaemonBridge;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "maestro-017-live-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn publication(dir: &Path) -> Option<serde_json::Value> {
    let raw = fs::read_to_string(dir.join("daemon.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    if value.get("port")?.as_u64().unwrap_or(0) > 0 {
        Some(value)
    } else {
        None
    }
}

fn wait_for_publication(dir: &Path) -> serde_json::Value {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(value) = publication(dir) {
            return value;
        }
        assert!(Instant::now() < deadline, "real daemon did not publish");
        thread::sleep(Duration::from_millis(30));
    }
}

fn wait_for_exit(child: &mut Child) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait().expect("try_wait") {
            Some(status) => {
                assert!(status.success(), "daemon exited with {status}");
                return;
            }
            None => {
                assert!(
                    Instant::now() < deadline,
                    "daemon did not exit after shutdown"
                );
                thread::sleep(Duration::from_millis(30));
            }
        }
    }
}

#[test]
fn tc025_tc106_live_daemon_bridge_delegation_and_shutdown() {
    let dir = temp_dir("bridge");
    let mut child = Command::new(env!("CARGO_BIN_EXE_maestro-desktop"))
        .arg("--daemon")
        .arg("--runtime-dir")
        .arg(&dir)
        .arg("--parent-pid")
        .arg(std::process::id().to_string())
        .arg("--session-id")
        .arg("sess-017-live")
        .arg("--db-dir")
        .arg(&dir)
        // The daemon treats stdin EOF as parent death. Keep the pipe owned by
        // `child` for the whole test, exactly as the desktop shell does.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn real --daemon process");

    let published = wait_for_publication(&dir);
    let instance_id = published["instance_id"]
        .as_str()
        .expect("publication instance_id")
        .to_string();
    let pid = published["pid"].as_u64().expect("publication pid") as u32;
    assert_eq!(pid, child.id(), "published pid must be the real OS child");

    let bridge = DaemonBridge::from_runtime_dir(dir.clone());
    let first = bridge.status(None, None).expect("live status");
    assert_eq!(first.daemon_state, "RUNNING");
    assert_eq!(first.instance_id.as_deref(), Some(instance_id.as_str()));
    assert_eq!(first.pid, Some(pid));
    assert!(
        first.uptime_ms.is_some(),
        "uptime_ms must come from JSON-RPC"
    );
    assert!(first.heartbeat_seq.is_some());
    assert_eq!(first.build.contract_version, "1.6.0");
    assert!(first.correlation_id.starts_with("cid-"));

    // A second observation must use the same live process and a fresh cid.
    let second = bridge.status(None, None).expect("second live status");
    assert_eq!(second.pid, Some(pid));
    assert_ne!(second.correlation_id, first.correlation_id);
    assert!(
        second.heartbeat_seq.unwrap_or(0) >= first.heartbeat_seq.unwrap_or(0),
        "heartbeat must not go backwards"
    );

    let shutdown = bridge
        .shutdown("graceful", "cid-017-live-shutdown-001")
        .expect("live graceful shutdown");
    assert_eq!(shutdown.state, "STOPPED");
    let cid = shutdown
        .correlation_id
        .clone()
        .expect("OperationResult carries the command cid");
    assert!(cid.starts_with("cid-"));
    wait_for_exit(&mut child);
    // The UI result and the daemon's own stdout must share one real cid.
    let output = child.wait_with_output().expect("daemon stdout");
    let logs = String::from_utf8_lossy(&output.stdout);
    assert!(
        logs.contains(&format!(
            "[maestro-daemon] command=system.shutdown outcome=ok correlation_id={cid}"
        )),
        "daemon log must reconcile with the UI correlation id: {logs}"
    );

    // Repeated shutdown is idempotent: a fresh cid, no second exit signal.
    let repeated = bridge
        .shutdown("graceful", "cid-017-live-shutdown-002")
        .expect("repeated shutdown is idempotent");
    assert_eq!(repeated.state, "ALREADY_STOPPED");
    assert_ne!(repeated.correlation_id, shutdown.correlation_id);

    let stopped = publication(&dir).expect("stopped publication remains");
    assert_eq!(stopped["stopped"], serde_json::json!(true));

    let _ = fs::remove_dir_all(&dir);
}
