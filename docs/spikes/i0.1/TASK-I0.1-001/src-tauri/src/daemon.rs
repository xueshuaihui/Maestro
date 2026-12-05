//! Daemon child process, heartbeat and status projection.
//!
//! The GUI spawns *its own executable* with `--daemon` (spawn boundary: fixed
//! argv, never a shell, never a user supplied path). The daemon writes
//! `heartbeat.json` once a second and appends one line per 5 seconds to
//! `harness.log`. It also exits by itself when its parent disappears, so a
//! crashed GUI cannot leave an orphan process behind.
//!
//! `DaemonStatus` is computed from the heartbeat file + `kill(pid, 0)`; the UI
//! never invents RUNNING, and a killed daemon degrades to STOPPED with the last
//! heartbeat time and a reason.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub const HEARTBEAT_FILE: &str = "heartbeat.json";
pub const LOG_FILE: &str = "harness.log";
pub const STALE_AFTER_MS: i64 = 5_000;
pub const BUNDLE_ID: &str = "com.maestro.spike.i0.1-001";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heartbeat {
    pub pid: u32,
    pub started_at_utc: String,
    pub updated_at_utc: String,
    pub updated_at_ms: i64,
    pub seq: u64,
    pub correlation_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DaemonStatus {
    pub state: String,
    pub pid: Option<u32>,
    pub started_at_utc: Option<String>,
    pub last_heartbeat_utc: Option<String>,
    pub heartbeat_age_ms: Option<i64>,
    pub heartbeat_path: String,
    pub log_path: String,
    pub reason: String,
}

#[derive(Default)]
pub struct DaemonState {
    pub child: Mutex<Option<Child>>,
    pub correlation_id: Mutex<Option<String>>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as i64, d as i64)
}

/// RFC3339 UTC timestamp without pulling a date crate, so it is unit testable.
pub fn rfc3339_from_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    // SAFETY: kill(pid, 0) only probes existence and sends no signal.
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if rc == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

pub fn data_dir_from_env() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join(BUNDLE_ID)
}

pub fn ensure_dir(path: &Path) -> std::io::Result<()> {
    fs::create_dir_all(path)
}

pub fn read_heartbeat(data_dir: &Path) -> Option<Heartbeat> {
    let text = fs::read_to_string(data_dir.join(HEARTBEAT_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Pure status projection: heartbeat + process liveness + clock.
pub fn evaluate_status(
    heartbeat: Option<Heartbeat>,
    alive: bool,
    now: i64,
    data_dir: &Path,
) -> DaemonStatus {
    let heartbeat_path = data_dir.join(HEARTBEAT_FILE).to_string_lossy().to_string();
    let log_path = data_dir.join(LOG_FILE).to_string_lossy().to_string();
    let Some(hb) = heartbeat else {
        return DaemonStatus {
            state: "STOPPED".to_string(),
            pid: None,
            started_at_utc: None,
            last_heartbeat_utc: None,
            heartbeat_age_ms: None,
            heartbeat_path,
            log_path,
            reason: "no heartbeat file yet".to_string(),
        };
    };

    let age = now.saturating_sub(hb.updated_at_ms);
    let state = if alive && age <= STALE_AFTER_MS {
        "RUNNING"
    } else if alive {
        "UNKNOWN"
    } else {
        "STOPPED"
    };
    let reason = match state {
        "RUNNING" => format!("heartbeat fresh ({age} ms old)"),
        "UNKNOWN" => format!("process {} is alive but the heartbeat is {age} ms old", hb.pid),
        _ => format!(
            "process {} is not alive; last heartbeat at {}",
            hb.pid, hb.updated_at_utc
        ),
    };

    DaemonStatus {
        state: state.to_string(),
        pid: Some(hb.pid),
        started_at_utc: Some(hb.started_at_utc),
        last_heartbeat_utc: Some(hb.updated_at_utc),
        heartbeat_age_ms: Some(age),
        heartbeat_path,
        log_path,
        reason,
    }
}

pub fn append_log(data_dir: &Path, line: &str) {
    if ensure_dir(data_dir).is_err() {
        return;
    }
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(data_dir.join(LOG_FILE))
    {
        let _ = writeln!(file, "{line}");
    }
}

fn write_heartbeat(data_dir: &Path, heartbeat: &Heartbeat) -> std::io::Result<()> {
    let path = data_dir.join(HEARTBEAT_FILE);
    let tmp = data_dir.join(".heartbeat.json.tmp");
    fs::write(&tmp, serde_json::to_vec(heartbeat)?)?;
    fs::rename(tmp, path)
}

fn arg_value(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1).cloned())
}

/// `--daemon` entry point. Never initialises a GUI.
pub fn run_daemon(args: &[String]) {
    let data_dir = arg_value(args, "--data-dir")
        .map(PathBuf::from)
        .unwrap_or_else(data_dir_from_env);
    let correlation_id = arg_value(args, "--correlation-id").unwrap_or_else(|| "daemon".to_string());
    let parent_pid: Option<i32> = arg_value(args, "--parent-pid").and_then(|v| v.parse().ok());

    if ensure_dir(&data_dir).is_err() {
        eprintln!("daemon: cannot create {}", data_dir.display());
        std::process::exit(2);
    }

    let started_ms = now_ms();
    let pid = std::process::id();
    append_log(
        &data_dir,
        &format!(
            "{} daemon started pid={pid} parent={:?} correlation_id={correlation_id}",
            rfc3339_from_ms(started_ms),
            parent_pid
        ),
    );

    let mut seq: u64 = 0;
    loop {
        if let Some(parent) = parent_pid {
            // SAFETY: getppid is a read-only probe.
            let current = unsafe { libc::getppid() };
            if current != parent {
                append_log(
                    &data_dir,
                    &format!(
                        "{} daemon exiting: parent {parent} is gone (now {current}) correlation_id={correlation_id}",
                        rfc3339_from_ms(now_ms())
                    ),
                );
                std::process::exit(0);
            }
        }

        seq += 1;
        let timestamp_ms = now_ms();
        let heartbeat = Heartbeat {
            pid,
            started_at_utc: rfc3339_from_ms(started_ms),
            updated_at_utc: rfc3339_from_ms(timestamp_ms),
            updated_at_ms: timestamp_ms,
            seq,
            correlation_id: correlation_id.clone(),
        };
        if write_heartbeat(&data_dir, &heartbeat).is_err() {
            eprintln!("daemon: cannot write heartbeat");
            std::process::exit(3);
        }
        if seq % 5 == 1 {
            append_log(
                &data_dir,
                &format!(
                    "{} daemon heartbeat seq={seq} pid={pid} correlation_id={correlation_id}",
                    heartbeat.updated_at_utc
                ),
            );
        }
        std::thread::sleep(Duration::from_millis(1_000));
    }
}

pub fn status(app: &AppHandle, state: &DaemonState) -> DaemonStatus {
    let data_dir = crate::build_info::data_dir(app);
    let heartbeat = read_heartbeat(&data_dir);

    // Reaping matters here: a daemon killed from outside becomes a zombie child
    // until wait() runs, and kill(pid, 0) reports zombies as alive. Without this
    // try_wait the UI would show UNKNOWN instead of STOPPED after "Kill Daemon".
    let mut managed_pid: Option<u32> = None;
    let mut managed_alive: Option<bool> = None;
    if let Ok(mut slot) = state.child.lock() {
        if let Some(child) = slot.as_mut() {
            match child.try_wait() {
                Ok(Some(_)) => {
                    managed_alive = Some(false);
                    *slot = None;
                }
                Ok(None) => {
                    managed_alive = Some(true);
                    managed_pid = Some(child.id());
                }
                Err(_) => managed_pid = Some(child.id()),
            }
        }
    }

    let alive = match heartbeat.as_ref() {
        Some(hb) if managed_pid == Some(hb.pid) => {
            managed_alive.unwrap_or_else(|| is_pid_alive(hb.pid))
        }
        Some(hb) => is_pid_alive(hb.pid),
        None => managed_alive.unwrap_or(false),
    };
    evaluate_status(heartbeat, alive, now_ms(), &data_dir)
}

pub fn start(app: &AppHandle, state: &DaemonState) -> Result<DaemonStatus, String> {
    let data_dir = crate::build_info::data_dir(app);
    ensure_dir(&data_dir).map_err(|e| format!("cannot create data dir: {e}"))?;

    {
        let mut child_slot = state.child.lock().map_err(|_| "daemon mutex poisoned".to_string())?;
        if let Some(child) = child_slot.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                return Ok(status(app, state));
            }
        }
        *child_slot = None;
    }

    // A stale heartbeat from an orphan is killed before a new daemon starts so
    // that a "new pid" is always a genuinely new process.
    if let Some(hb) = read_heartbeat(&data_dir) {
        if is_pid_alive(hb.pid) {
            // SAFETY: we verified the pid came from our own heartbeat file.
            unsafe {
                libc::kill(hb.pid as libc::pid_t, libc::SIGTERM);
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }

    let exe = std::env::current_exe().map_err(|e| format!("cannot resolve own executable: {e}"))?;
    let correlation_id = format!("sess-{}-{}", std::process::id(), now_ms());
    let child = Command::new(&exe)
        .arg("--daemon")
        .arg("--data-dir")
        .arg(&data_dir)
        .arg("--correlation-id")
        .arg(&correlation_id)
        .arg("--parent-pid")
        .arg(std::process::id().to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn failed: {e}"))?;

    let pid = child.id();
    append_log(
        &data_dir,
        &format!(
            "{} app spawned daemon pid={pid} correlation_id={correlation_id}",
            rfc3339_from_ms(now_ms())
        ),
    );

    if let Ok(mut slot) = state.child.lock() {
        *slot = Some(child);
    }
    if let Ok(mut slot) = state.correlation_id.lock() {
        *slot = Some(correlation_id);
    }

    // Give the daemon up to ~2.5 s to publish its first heartbeat.
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(100));
        let current = status(app, state);
        if current.state == "RUNNING" {
            return Ok(current);
        }
    }
    Ok(status(app, state))
}

pub fn stop(app: &AppHandle, state: &DaemonState) -> Result<DaemonStatus, String> {
    let data_dir = crate::build_info::data_dir(app);
    let mut stopped_pid = None;
    if let Ok(mut slot) = state.child.lock() {
        if let Some(mut child) = slot.take() {
            stopped_pid = Some(child.id());
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    if let Some(hb) = read_heartbeat(&data_dir) {
        if is_pid_alive(hb.pid) {
            // SAFETY: pid comes from our own heartbeat file.
            unsafe {
                libc::kill(hb.pid as libc::pid_t, libc::SIGTERM);
            }
            std::thread::sleep(Duration::from_millis(200));
            stopped_pid = Some(hb.pid);
        }
    }
    append_log(
        &data_dir,
        &format!(
            "{} app stopped daemon pid={:?} correlation_id={}",
            rfc3339_from_ms(now_ms()),
            stopped_pid,
            state
                .correlation_id
                .lock()
                .ok()
                .and_then(|c| c.clone())
                .unwrap_or_else(|| "app".to_string())
        ),
    );

    let mut current = status(app, state);
    if current.state == "RUNNING" {
        current.reason = "stop requested but the process still answers".to_string();
    }
    Ok(current)
}

/// Kill the daemon child on explicit quit so no process survives the app.
pub fn shutdown_managed(app: &AppHandle) {
    let state = app.state::<DaemonState>();
    let _ = stop(app, &state);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hb(pid: u32, updated_at_ms: i64) -> Heartbeat {
        Heartbeat {
            pid,
            started_at_utc: rfc3339_from_ms(updated_at_ms - 10_000),
            updated_at_utc: rfc3339_from_ms(updated_at_ms),
            updated_at_ms,
            seq: 7,
            correlation_id: "test".to_string(),
        }
    }

    #[test]
    fn rfc3339_epoch_and_known_instant() {
        assert_eq!(rfc3339_from_ms(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_from_ms(1_767_225_600_000), "2026-01-01T00:00:00Z");
        assert_eq!(rfc3339_from_ms(1_767_225_600_000 + 3_661_000), "2026-01-01T01:01:01Z");
    }

    #[test]
    fn running_requires_a_live_process_and_a_fresh_heartbeat() {
        let dir = PathBuf::from("/tmp/harness-test");
        let now = 1_767_225_600_000;
        let running = evaluate_status(Some(hb(42, now - 500)), true, now, &dir);
        assert_eq!(running.state, "RUNNING");
        assert_eq!(running.pid, Some(42));
        assert_eq!(running.heartbeat_age_ms, Some(500));

        let stale = evaluate_status(Some(hb(42, now - 20_000)), true, now, &dir);
        assert_eq!(stale.state, "UNKNOWN");

        let dead = evaluate_status(Some(hb(42, now - 20_000)), false, now, &dir);
        assert_eq!(dead.state, "STOPPED");
        assert!(dead.reason.contains("not alive"), "{}", dead.reason);
        assert!(dead.last_heartbeat_utc.is_some());
    }

    #[test]
    fn missing_heartbeat_is_stopped_with_a_reason() {
        let status = evaluate_status(None, false, now_ms(), Path::new("/tmp/harness-test"));
        assert_eq!(status.state, "STOPPED");
        assert_eq!(status.pid, None);
        assert_eq!(status.reason, "no heartbeat file yet");
    }

    #[test]
    fn pid_liveness_probe_is_honest() {
        assert!(is_pid_alive(std::process::id()));
        assert!(!is_pid_alive(0));
        // 999_999 is not a live pid on macOS (max pid is far lower).
        assert!(!is_pid_alive(999_999));
    }

    #[test]
    fn heartbeat_round_trips_through_json() {
        let original = hb(7, 1_767_225_600_000);
        let text = serde_json::to_string(&original).unwrap();
        let parsed: Heartbeat = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.pid, 7);
        assert_eq!(parsed.seq, 7);
        assert!(text.contains("correlation_id"));
    }
}
