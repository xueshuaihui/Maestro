//! Daemon child process, heartbeat and status projection.
//!
//! The GUI spawns *its own executable* with `--daemon` (spawn boundary: fixed
//! argv, never a shell, never a user supplied path). The daemon writes
//! `heartbeat.json` once a second and appends one line per 5 seconds to
//! `harness.log`. It also exits by itself when its parent disappears, so a
//! crashed GUI cannot leave an orphan process behind.
//!
//! `DaemonStatus` is computed from the heartbeat file + a platform liveness probe; the UI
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
pub const LOCK_FILE: &str = "daemon.lock";
/// Tolerance when comparing `ps -o etime=` (1 s resolution) to the heartbeat.
pub const IDENTITY_TOLERANCE_MS: i64 = 5_000;
pub const BUNDLE_ID: &str = crate::platform::BUNDLE_ID;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heartbeat {
    pub pid: u32,
    pub started_at_utc: String,
    /// Epoch ms of this daemon's own start; used for pid-identity checks.
    #[serde(default)]
    pub started_at_ms: i64,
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
    crate::platform::is_process_alive(pid)
}

pub fn data_dir_from_env() -> PathBuf {
    crate::platform::app_data_dir(BUNDLE_ID)
        .unwrap_or_else(|| std::env::temp_dir().join(BUNDLE_ID))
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
    crate::platform::replace_atomic(&tmp, &path)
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
            if !crate::platform::parent_is_alive(parent) {
                append_log(
                    &data_dir,
                    &format!(
                        "{} daemon exiting: parent {parent} is gone (state=PARENT_GONE) correlation_id={correlation_id}",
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
            started_at_ms: started_ms,
            updated_at_utc: rfc3339_from_ms(timestamp_ms),
            updated_at_ms: timestamp_ms,
            seq,
            correlation_id: correlation_id.clone(),
        };
        if let Err(error) = write_heartbeat(&data_dir, &heartbeat) {
            // Diagnosable on disk: the reason must reach harness.log, not a
            // null stderr that nobody can read after the fact.
            append_log(
                &data_dir,
                &format!(
                    "{} daemon exiting: heartbeat write failed ({}): {error} correlation_id={correlation_id}",
                    rfc3339_from_ms(now_ms()),
                    data_dir.join(HEARTBEAT_FILE).display()
                ),
            );
            eprintln!("daemon: cannot write heartbeat: {error}");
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
    // until wait() runs, and a liveness probe reports zombies as alive. Without this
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

/// Identity of a process as reported by the OS, used before anything is signalled.
pub type ProcessIdentity = crate::platform::ProcessIdentity;

/// Parse a BSD `etime` value: `[[dd-]hh:]mm:ss` (Unix `ps` only).
#[cfg(unix)]
pub fn parse_etime(raw: &str) -> Option<i64> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let (days, rest) = match text.split_once('-') {
        Some((days, rest)) => (days.parse::<i64>().ok()?, rest),
        None => (0, text),
    };
    let parts: Vec<i64> = rest
        .split(':')
        .map(|part| part.parse::<i64>().unwrap_or(-1))
        .collect();
    if parts.iter().any(|value| *value < 0) {
        return None;
    }
    let seconds = match parts.as_slice() {
        [minutes, seconds] => minutes * 60 + seconds,
        [hours, minutes, seconds] => hours * 3600 + minutes * 60 + seconds,
        _ => return None,
    };
    Some(days * 86_400 + seconds)
}

pub fn probe_process(pid: u32) -> Option<ProcessIdentity> {
    crate::platform::probe_process(pid)
}

/// A pid read from a file is only "ours" when liveness, process start time and
/// argv all agree with what our own daemon would have produced. Signalling or
/// adopting anything else could hit a reused pid (i.e. an unrelated process).
pub fn is_our_daemon(identity: &ProcessIdentity, started_at_ms: i64, exe: &Path, data_dir: &Path) -> bool {
    crate::platform::identity_matches_daemon(identity, started_at_ms, exe, data_dir)
}

/// Lock content: who holds the spawn lock, and since when.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockRecord {
    pub pid: u32,
    pub started_at_ms: i64,
}

/// A lock is stale when its holder is gone, or when the pid now belongs to a
/// process that started *before* the lock was written (pid reuse).
pub fn lock_is_stale(record: &LockRecord, holder_alive: bool, holder_start_epoch_ms: Option<i64>) -> bool {
    // A lock written by this very process is not stale: it is being held right now.
    if record.pid == std::process::id() {
        return false;
    }
    if !holder_alive {
        return true;
    }
    match holder_start_epoch_ms {
        Some(started) => started + IDENTITY_TOLERANCE_MS < record.started_at_ms,
        // Identity unreadable: never steal a lock we cannot disprove.
        None => false,
    }
}

/// Exclusive spawn lock. Held for the whole check-then-spawn window so two
/// concurrent starts cannot each spawn a daemon.
#[derive(Debug)]
pub struct StartLock {
    path: PathBuf,
}

impl StartLock {
    pub fn acquire(data_dir: &Path) -> Result<StartLock, String> {
        let path = data_dir.join(LOCK_FILE);
        for attempt in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let record = LockRecord {
                        pid: std::process::id(),
                        started_at_ms: now_ms(),
                    };
                    let _ = writeln!(file, "{}", serde_json::to_string(&record).unwrap_or_default());
                    return Ok(StartLock { path });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    let record = fs::read_to_string(&path)
                        .ok()
                        .and_then(|text| serde_json::from_str::<LockRecord>(&text).ok());
                    let stale = match record.as_ref() {
                        Some(record) => lock_is_stale(
                            record,
                            is_pid_alive(record.pid),
                            probe_process(record.pid).map(|identity| identity.start_epoch_ms),
                        ),
                        // Unparseable lock content cannot be trusted either.
                        None => true,
                    };
                    if stale && attempt == 0 {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    return Err(match record {
                        Some(record) => format!(
                            "DAEMON_START_LOCKED: pid {} holds {} (started {})",
                            record.pid,
                            path.display(),
                            rfc3339_from_ms(record.started_at_ms)
                        ),
                        None => format!("DAEMON_START_LOCKED: {}", path.display()),
                    });
                }
                Err(error) => return Err(format!("DAEMON_LOCK_FAILED: {} ({error})", path.display())),
            }
        }
        Err(format!("DAEMON_LOCK_FAILED: could not take {}", path.display()))
    }
}

impl Drop for StartLock {
    fn drop(&mut self) {
        // Only remove the lock if it is still ours; another process may have
        // legitimately recovered it after we were declared stale.
        let ours = fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<LockRecord>(&text).ok())
            .map(|record| record.pid == std::process::id())
            .unwrap_or(true);
        if ours {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// The only place that may signal a pid that is not our managed child handle.
/// It refuses unless pid + start time + argv prove the process is our daemon.
pub fn stop_unmanaged(data_dir: &Path, heartbeat: &Heartbeat) -> Result<u32, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot resolve own executable: {e}"))?;
    let identity = probe_process(heartbeat.pid)
        .ok_or_else(|| format!("REFUSED_TO_SIGNAL: pid {} identity is unreadable; nothing was signalled", heartbeat.pid))?;
    if !is_our_daemon(&identity, heartbeat.started_at_ms, &exe, data_dir) {
        return Err(format!(
            "REFUSED_TO_SIGNAL: pid {} does not match this harness (argv='{}', started~{} vs heartbeat {}); nothing was signalled",
            heartbeat.pid, identity.command, identity.start_epoch_ms, heartbeat.started_at_ms
        ));
    }
    // Identity was verified immediately above; the platform layer signals it.
    crate::platform::terminate_process(heartbeat.pid)?;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(50));
        if !is_pid_alive(heartbeat.pid) {
            break;
        }
    }
    Ok(heartbeat.pid)
}

pub fn start(app: &AppHandle, state: &DaemonState) -> Result<DaemonStatus, String> {
    let data_dir = crate::build_info::data_dir(app);
    ensure_dir(&data_dir).map_err(|e| format!("cannot create data dir: {e}"))?;

    // The lock covers the whole check-then-spawn window, so concurrent starts
    // cannot both spawn a daemon.
    let _lock = StartLock::acquire(&data_dir)?;

    {
        let mut child_slot = state.child.lock().map_err(|_| "daemon mutex poisoned".to_string())?;
        if let Some(child) = child_slot.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                return Ok(status(app, state));
            }
        }
        *child_slot = None;
    }

    let exe = std::env::current_exe().map_err(|e| format!("cannot resolve own executable: {e}"))?;

    // A pid is never signalled because it appears in heartbeat.json. If a
    // pre-existing daemon is alive, it is adopted only when pid + start time +
    // identity proves it is ours; otherwise we refuse instead of killing an
    // unrelated process or double-spawning.
    if let Some(heartbeat) = read_heartbeat(&data_dir) {
        if is_pid_alive(heartbeat.pid) {
            let identity = probe_process(heartbeat.pid);
            let verified = identity
                .as_ref()
                .map(|identity| is_our_daemon(identity, heartbeat.started_at_ms, &exe, &data_dir))
                .unwrap_or(false);
            if verified {
                append_log(
                    &data_dir,
                    &format!(
                        "{} app adopted pre-existing daemon pid={} (identity verified: pid, start time, platform identity); nothing was signalled",
                        rfc3339_from_ms(now_ms()),
                        heartbeat.pid
                    ),
                );
                return Ok(status(app, state));
            }
            append_log(
                &data_dir,
                &format!(
                    "{} app refused to signal pid={} (identity not verified: argv={:?}) and will not double-spawn",
                    rfc3339_from_ms(now_ms()),
                    heartbeat.pid,
                    identity.as_ref().map(|i| i.command.clone())
                ),
            );
            return Err(format!(
                "PRE_EXISTING_DAEMON_UNVERIFIED: pid {} does not match this harness (platform identity/start time); nothing was signalled and no second daemon was spawned",
                heartbeat.pid
            ));
        }
    }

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
        *slot = Some(correlation_id.clone());
    }

    // Give the daemon up to ~2.5 s to publish its first heartbeat.
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(100));
        let current = status(app, state);
        if current.state == "RUNNING" {
            return Ok(current);
        }
    }

    // A child that is already dead never publishes a heartbeat, so the stale
    // heartbeat from a *previous* daemon would make the UI report the old pid
    // and "process N is not alive" (the verifier saw pid 28880 after starting
    // 22376/40768). Name the new pid and its exit code instead.
    let mut current = status(app, state);
    let exited = {
        let mut slot = match state.child.lock() {
            Ok(slot) => slot,
            Err(_) => return Ok(current),
        };
        match slot.as_mut().map(|child| child.try_wait()) {
            Some(Ok(Some(exit))) => {
                *slot = None;
                Some(exit.code())
            }
            _ => None,
        }
    };
    if let Some(exit_code) = exited {
        let line = format!(
            "{} app start: daemon pid={pid} exited before publishing a heartbeat (exit={:?}) correlation_id={correlation_id}",
            rfc3339_from_ms(now_ms()),
            exit_code
        );
        append_log(&data_dir, &line);
        current = status_for_dead_child(current, pid, exit_code);
    }
    Ok(current)
}

/// Project a freshly spawned child that died before its first heartbeat onto
/// the status the UI shows: the new pid and its exit code replace the stale
/// heartbeat of a previous daemon, so the reason is actionable.
pub fn status_for_dead_child(base: DaemonStatus, pid: u32, exit_code: Option<i32>) -> DaemonStatus {
    DaemonStatus {
        state: "STOPPED".to_string(),
        pid: Some(pid),
        started_at_utc: None,
        last_heartbeat_utc: None,
        heartbeat_age_ms: None,
        reason: format!(
            "DAEMON_EXITED_EARLY: spawned daemon pid {pid} exited with {} before publishing a heartbeat; see {}",
            exit_code.map(|code| code.to_string()).unwrap_or_else(|| "no exit code".to_string()),
            base.log_path
        ),
        heartbeat_path: base.heartbeat_path,
        log_path: base.log_path,
    }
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
    if stopped_pid.is_none() {
        if let Some(heartbeat) = read_heartbeat(&data_dir) {
            if is_pid_alive(heartbeat.pid) {
                match stop_unmanaged(&data_dir, &heartbeat) {
                    Ok(pid) => stopped_pid = Some(pid),
                    Err(refusal) => {
                        // Not ours: keep it running and say so in the UI.
                        append_log(
                            &data_dir,
                            &format!("{} app stop refused: {refusal}", rfc3339_from_ms(now_ms())),
                        );
                        let mut current = status(app, state);
                        current.reason = refusal;
                        return Ok(current);
                    }
                }
            }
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
    use std::process::Command;

    fn hb(pid: u32, updated_at_ms: i64) -> Heartbeat {
        Heartbeat {
            pid,
            started_at_utc: rfc3339_from_ms(updated_at_ms - 10_000),
            started_at_ms: updated_at_ms - 10_000,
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
    fn a_child_that_died_before_its_first_heartbeat_names_the_new_pid() {
        let dir = PathBuf::from("/tmp/harness-test");
        let now = 1_767_225_600_000;
        // Stale heartbeat of the *previous* daemon (pid 28880) is what the UI
        // used to keep showing after starting pid 22376.
        let stale = evaluate_status(Some(hb(28880, now - 60_000)), false, now, &dir);
        assert_eq!(stale.pid, Some(28880));

        let projected = status_for_dead_child(stale, 22376, Some(0));
        assert_eq!(projected.state, "STOPPED");
        assert_eq!(projected.pid, Some(22376));
        assert!(projected.reason.contains("DAEMON_EXITED_EARLY"), "{}", projected.reason);
        assert!(projected.reason.contains("22376"), "{}", projected.reason);
        assert!(projected.reason.contains("exit"), "{}", projected.reason);
        assert!(projected.reason.contains("harness.log"), "{}", projected.reason);
        assert!(projected.last_heartbeat_utc.is_none());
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
        // A reaped child is a real dead pid on every platform (no magic number).
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--print-build-info")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        child.wait().unwrap();
        assert!(!is_pid_alive(pid));
    }

    #[test]
    fn heartbeat_round_trips_through_json() {
        let original = hb(7, 1_767_225_600_000);
        let text = serde_json::to_string(&original).unwrap();
        let parsed: Heartbeat = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.pid, 7);
        assert_eq!(parsed.seq, 7);
        assert_eq!(parsed.started_at_ms, 1_767_225_600_000 - 10_000);
        assert!(text.contains("correlation_id"));
    }

    fn temp_daemon_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maestro-daemon-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn etime_parsing_covers_all_bsd_forms() {
        assert_eq!(parse_etime("00:05"), Some(5));
        assert_eq!(parse_etime("01:23"), Some(83));
        assert_eq!(parse_etime("02:03:04"), Some(7_384));
        assert_eq!(parse_etime("1-02:03:04"), Some(93_784));
        assert_eq!(parse_etime(""), None);
        assert_eq!(parse_etime("garbage"), None);
        assert_eq!(parse_etime("aa:bb"), None);
    }

    #[cfg(unix)]
    #[test]
    fn pid_identity_requires_matching_argv_start_time_and_data_dir() {
        let exe = std::env::current_exe().unwrap();
        let data_dir = temp_daemon_dir("identity");
        let started = 1_000_000_i64;

        // Baseline: exactly the argv/start time/data dir our daemon would have.
        let forged = ProcessIdentity {
            command: format!("{} --daemon --data-dir {}", exe.display(), data_dir.display()),
            exe_path: exe.to_string_lossy().to_string(),
            start_epoch_ms: started,
        };
        assert!(is_our_daemon(&forged, started, &exe, &data_dir));

        // Start time off by a minute ⇒ refused (pid reuse protection).
        assert!(!is_our_daemon(&forged, started + 60_000, &exe, &data_dir));

        // Right start time but another instance's data dir ⇒ refused.
        assert!(!is_our_daemon(&forged, started, &exe, Path::new("/tmp/somewhere-else")));

        // Right start time and data dir but no --daemon flag ⇒ not a daemon.
        let not_a_daemon = ProcessIdentity {
            command: format!("{} --data-dir {}", exe.display(), data_dir.display()),
            exe_path: exe.to_string_lossy().to_string(),
            start_epoch_ms: started,
        };
        assert!(!is_our_daemon(&not_a_daemon, started, &exe, &data_dir));

        // Another binary entirely ⇒ refused.
        let other_binary = ProcessIdentity {
            command: format!("/usr/bin/other --daemon --data-dir {}", data_dir.display()),
            exe_path: "/usr/bin/other".to_string(),
            start_epoch_ms: started,
        };
        assert!(!is_our_daemon(&other_binary, started, &exe, &data_dir));

        // A real probe (if `ps` is available in this environment) of this test
        // process must never be mistaken for the daemon.
        if let Some(own) = probe_process(std::process::id()) {
            assert!(!is_our_daemon(&own, own.start_epoch_ms, &exe, &data_dir));
        }
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn refuses_to_signal_a_pid_whose_identity_does_not_match() {
        let data_dir = temp_daemon_dir("refuse-signal");
        let me = std::process::id();
        let forged = Heartbeat {
            pid: me,
            started_at_utc: rfc3339_from_ms(1_000),
            started_at_ms: 1_000,
            updated_at_utc: rfc3339_from_ms(now_ms()),
            updated_at_ms: now_ms(),
            seq: 1,
            correlation_id: "test".to_string(),
        };
        let refusal = stop_unmanaged(&data_dir, &forged).unwrap_err();
        assert!(refusal.starts_with("REFUSED_TO_SIGNAL"), "{refusal}");
        assert!(refusal.contains("nothing was signalled"), "{refusal}");
        // The process (this test) is obviously still alive.
        assert!(is_pid_alive(me));
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn a_second_spawn_is_refused_while_the_lock_is_held() {
        let data_dir = temp_daemon_dir("lock-held");
        let first = StartLock::acquire(&data_dir).expect("first acquire");
        assert!(data_dir.join(LOCK_FILE).is_file());
        let second = StartLock::acquire(&data_dir).unwrap_err();
        assert!(second.starts_with("DAEMON_START_LOCKED"), "{second}");
        drop(first);
        assert!(!data_dir.join(LOCK_FILE).exists());
        // …and it can be taken again afterwards.
        let third = StartLock::acquire(&data_dir).expect("re-acquire after release");
        drop(third);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn lock_is_recovered_after_the_holder_died() {
        let data_dir = temp_daemon_dir("lock-stale");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--print-build-info")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let dead_pid = child.id();
        child.wait().unwrap();
        let dead = LockRecord {
            pid: dead_pid,
            started_at_ms: now_ms() - 60_000,
        };
        fs::write(
            data_dir.join(LOCK_FILE),
            serde_json::to_string(&dead).unwrap(),
        )
        .unwrap();
        let recovered = StartLock::acquire(&data_dir).expect("stale lock must be recovered");
        let text = fs::read_to_string(data_dir.join(LOCK_FILE)).unwrap();
        let now: LockRecord = serde_json::from_str(&text).unwrap();
        assert_eq!(now.pid, std::process::id());
        drop(recovered);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn lock_staleness_is_a_pure_decision() {
        let record = LockRecord {
            pid: 42,
            started_at_ms: 1_000_000,
        };
        // Holder gone ⇒ stale.
        assert!(lock_is_stale(&record, false, None));
        // Holder alive and started after the lock was written ⇒ held.
        assert!(!lock_is_stale(&record, true, Some(1_000_400)));
        // pid reuse: the pid now belongs to a process that predates the lock.
        assert!(lock_is_stale(&record, true, Some(1_000_000 - 60_000)));
        // Identity unreadable ⇒ never steal.
        assert!(!lock_is_stale(&record, true, None));
    }
}
