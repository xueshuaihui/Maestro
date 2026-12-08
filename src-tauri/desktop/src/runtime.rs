//! Runtime publication file shared by the desktop shell and the daemon.
//!
//! The daemon owns this file; the desktop only reads it. It is the discovery
//! channel (port + one-shot token) and the heartbeat source. Liveness is never
//! decided from this file alone: a fresh file with a dead socket is exactly the
//! stale-healthy state AC-02 forbids, so `client::probe` always follows the file
//! with a real TCP round trip.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Bumped only when the on-disk shape changes incompatibly. A reader that sees
/// an unknown schema treats the file as unusable rather than guessing.
pub const RUNTIME_SCHEMA: &str = "maestro.daemon.runtime/1";

/// File name inside the runtime directory. The `.tmp` sibling is never read.
pub const RUNTIME_FILE: &str = "daemon.json";

/// Heartbeat cadence. The stale threshold is three missed beats.
pub const HEARTBEAT_INTERVAL_MS: u64 = 1000;

/// A heartbeat older than this is not evidence of a live daemon.
pub const HEARTBEAT_STALE_MS: u64 = 3000;

/// How long a single status probe may take end to end.
pub const PROBE_TIMEOUT_MS: u64 = 800;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonRuntime {
    pub schema: String,
    pub instance_id: String,
    pub pid: u32,
    pub parent_pid: u32,
    pub session_id: String,
    pub port: u16,
    pub token: String,
    pub started_at: String,
    pub heartbeat_seq: u64,
    pub heartbeat_at: String,
    pub updated_at_ms: u64,
    pub last_idempotency_key: Option<String>,
    /// Set only by an explicit `system.shutdown`; a crash leaves it false.
    pub stopped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeReadError {
    NotFound,
    Corrupt(String),
    UnsupportedSchema(String),
}

impl RuntimeReadError {
    /// Stable reason token reported to the UI and to the log.
    pub fn reason(&self) -> &'static str {
        match self {
            RuntimeReadError::NotFound => "no_runtime_file",
            RuntimeReadError::Corrupt(_) => "runtime_file_corrupt",
            RuntimeReadError::UnsupportedSchema(_) => "runtime_schema_unsupported",
        }
    }
}

pub fn runtime_path(dir: &Path) -> PathBuf {
    dir.join(RUNTIME_FILE)
}

pub fn read_runtime(dir: &Path) -> Result<DaemonRuntime, RuntimeReadError> {
    let path = runtime_path(dir);
    let raw = match fs::read_to_string(&path) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(RuntimeReadError::NotFound)
        }
        Err(error) => return Err(RuntimeReadError::Corrupt(error.to_string())),
    };
    let parsed: DaemonRuntime = serde_json::from_str(&raw)
        .map_err(|error| RuntimeReadError::Corrupt(error.to_string()))?;
    if parsed.schema != RUNTIME_SCHEMA {
        return Err(RuntimeReadError::UnsupportedSchema(parsed.schema));
    }
    Ok(parsed)
}

/// Write through a temporary file so a crash can never leave a half-written
/// `daemon.json`: readers would then parse garbage and the UI would report a
/// corrupt daemon while the process is perfectly healthy.
pub fn write_runtime_atomic(dir: &Path, runtime: &DaemonRuntime) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let final_path = runtime_path(dir);
    let tmp_path = dir.join(format!("{RUNTIME_FILE}.tmp"));
    let bytes = serde_json::to_vec_pretty(runtime)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    {
        let mut file = fs::File::create(&tmp_path)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }
    fs::rename(&tmp_path, &final_path)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Milliseconds since the last heartbeat, saturating at zero for clock skew.
pub fn age_ms(runtime: &DaemonRuntime, now: u64) -> u64 {
    now.saturating_sub(runtime.updated_at_ms)
}

pub fn is_fresh(runtime: &DaemonRuntime, now: u64) -> bool {
    age_ms(runtime, now) <= HEARTBEAT_STALE_MS
}

/// RFC3339 UTC with second precision, computed from the system clock.
///
/// The daemon ships no date crate (D-K7 boundary for the desktop crate's direct
/// dependency list), so civil-date conversion is done with the standard
/// days-to-civil algorithm.
pub fn rfc3339_from_ms(ms: u64) -> String {
    let seconds = (ms / 1000) as i64;
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    // Howard Hinnant's `civil_from_days`, valid for the whole proleptic range.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-015-{tag}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn sample() -> DaemonRuntime {
        DaemonRuntime {
            schema: RUNTIME_SCHEMA.to_string(),
            instance_id: "inst-abc".to_string(),
            pid: 4242,
            parent_pid: 1111,
            session_id: "sess-1".to_string(),
            port: 51_234,
            token: "t0ken".to_string(),
            started_at: "2026-12-08T00:00:00Z".to_string(),
            heartbeat_seq: 7,
            heartbeat_at: "2026-12-08T00:00:06Z".to_string(),
            updated_at_ms: 1_000,
            last_idempotency_key: None,
            stopped: false,
        }
    }

    #[test]
    fn tc043_runtime_round_trips_through_the_atomic_file() {
        let dir = temp_dir("roundtrip");
        let runtime = sample();
        write_runtime_atomic(&dir, &runtime).expect("write must succeed");
        assert!(
            !dir.join("daemon.json.tmp").exists(),
            "the temporary file must not survive a successful write"
        );
        assert_eq!(read_runtime(&dir).expect("read must succeed"), runtime);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_boundary_missing_and_corrupt_runtime_files_fail_closed() {
        let dir = temp_dir("missing");
        assert_eq!(read_runtime(&dir), Err(RuntimeReadError::NotFound));

        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(runtime_path(&dir), b"{ not json").expect("write corrupt");
        match read_runtime(&dir) {
            Err(RuntimeReadError::Corrupt(_)) => {}
            other => panic!("corrupt file must not be accepted: {other:?}"),
        }
        assert_eq!(
            read_runtime(&dir).unwrap_err().reason(),
            "runtime_file_corrupt"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_boundary_unknown_runtime_schema_is_rejected_not_guessed() {
        let dir = temp_dir("schema");
        let mut runtime = sample();
        runtime.schema = "maestro.daemon.runtime/999".to_string();
        write_runtime_atomic(&dir, &runtime).expect("write");
        match read_runtime(&dir) {
            Err(RuntimeReadError::UnsupportedSchema(seen)) => {
                assert_eq!(seen, "maestro.daemon.runtime/999")
            }
            other => panic!("unknown schema must be rejected: {other:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_staleness_boundary_is_inclusive_at_the_threshold() {
        let runtime = sample();
        let now = runtime.updated_at_ms;
        assert_eq!(age_ms(&runtime, now), 0);
        assert!(is_fresh(&runtime, now + HEARTBEAT_STALE_MS));
        assert!(!is_fresh(&runtime, now + HEARTBEAT_STALE_MS + 1));
        // A clock that jumps backwards must not produce a huge "age".
        assert_eq!(age_ms(&runtime, 0), 0);
    }

    #[test]
    fn tc043_rfc3339_matches_known_instants() {
        assert_eq!(rfc3339_from_ms(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_from_ms(1_700_000_000_000), "2023-11-14T22:13:20Z");
        // Leap day, to keep the civil-date conversion honest.
        assert_eq!(rfc3339_from_ms(1_709_164_800_000), "2024-02-29T00:00:00Z");
    }
}
