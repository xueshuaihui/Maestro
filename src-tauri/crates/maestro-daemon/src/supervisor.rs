//! Supervisor seam frozen by TASK-I1.1-017 (WP-B) and owned by TASK-I1.1-003.
//!
//! TASK-I1.1-003 adds a std-only cross-process [`InstanceLock`] beside the
//! frozen [`SupervisorApi`] three-entry seam. The real `--daemon` process takes
//! the lock before it binds or publishes; [`RealDaemonSupervisor`] reads the
//! same lock together with the real runtime publication and the real loopback
//! JSON-RPC reply used by `<desktop exe> --daemon`. No pid, socket, token or
//! health state is invented, and the three frozen signatures are unchanged.
//!
//! SEC2 round 2 replaced the previous create-new/tombstone file protocol with
//! an OS-owned advisory lock: the kernel, not a check-then-act file operation,
//! arbitrates ownership. Unix uses `flock` on the stable lock-file descriptor;
//! Windows uses `LockFileEx`. The OS releases the lock automatically when the
//! owning process dies (including `kill -9`), and a live owner refuses every
//! contender with a single atomic syscall, so stale recovery cannot rename or
//! delete a newer owner's lock.
//!
//! Crash backoff/restart and zombie reaping remain out of scope for 003.
//!
//! This crate stays dependency-free (D-K7), so the small JSON reader below is
//! intentionally strict and private: it accepts only the shapes the contract
//! actually uses (objects, strings, non-negative integers, booleans, null).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Publication file name, mirrored from `desktop/src/runtime.rs`.
pub const RUNTIME_FILE: &str = "daemon.json";
/// Publication schema, mirrored from `desktop/src/runtime.rs`.
pub const RUNTIME_SCHEMA: &str = "maestro.daemon.runtime/1";
/// A heartbeat older than this is not evidence of a live daemon, mirrored from
/// `desktop/src/runtime.rs`. It is a threshold, never a substitute for a probe.
pub const HEARTBEAT_STALE_MS: u64 = 3_000;
/// Cross-process lock file name. Fixed so every contender races the same path.
pub const INSTANCE_LOCK_FILE: &str = "daemon.lock";
/// Lock record schema. An unknown schema is rejected, never guessed.
pub const INSTANCE_LOCK_SCHEMA: &str = "maestro.daemon.lock/1";

/// Stable reason tokens for lock outcomes. None of them carries a token,
/// password, path detail or private reasoning content.
pub mod lock_reason {
    pub const HELD: &str = "instance_lock_held";
    pub const CORRUPT: &str = "instance_lock_corrupt";
    pub const IDENTITY_MISMATCH: &str = "instance_lock_identity_mismatch";
    pub const LIVE_PUBLICATION: &str = "live_publication_present";
    pub const RECOVERY_LOST: &str = "instance_lock_recovery_lost";
    pub const UNAVAILABLE: &str = "instance_lock_unavailable";
}

const PROBE_TIMEOUT: Duration = Duration::from_millis(800);
const MAX_JSON_DEPTH: usize = 32;

/// Platform-native advisory locking via direct FFI declarations. No third-party
/// crate is added (D-K7): every symbol below is a stable OS ABI.
///
/// SAFETY justification shared by both platforms:
/// * the file descriptor/handle is owned by the `File` we pass in and is valid
///   for the whole call; the lock is released when that `File` is dropped or
///   when the process exits, including abnormal termination;
/// * `flock` takes only plain integer arguments and touches no process memory;
/// * `LockFileEx` receives a zero-initialised OVERLAPPED structure and a
///   `DWORD` range, so it neither reads nor writes caller memory beyond those
///   documented fixed-size fields.
mod os_lock {
    use std::fs::File;
    #[cfg(unix)]
    use std::os::fd::AsRawFd;
    #[cfg(windows)]
    use std::os::windows::io::AsRawHandle;

    /// Result of one non-blocking exclusive lock attempt.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TryLock {
        Acquired,
        Contended,
        Failed,
    }

    #[cfg(unix)]
    pub fn try_lock(file: &File) -> TryLock {
        // Linux/macOS agree on LOCK_EX=2, LOCK_NB=4 for flock(2). `flock` is
        // advisory, kernel-owned, and tied to the open file description, so a
        // second descriptor in the same or another process contends.
        type RawFdInt = i32;
        const LOCK_EX_NB: RawFdInt = 2 | 4;
        extern "C" {
            fn flock(fd: RawFdInt, operation: RawFdInt) -> RawFdInt;
        }
        // SAFETY: `fd` is alive for this call; `flock` only uses scalar args.
        let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX_NB) };
        if rc == 0 {
            TryLock::Acquired
        } else {
            // EWOULDBLOCK/EAGAIN (contention) are 11 on Linux and 35 on macOS;
            // both mean "another owner holds the lock", nothing else.
            let err = std::io::Error::last_os_error();
            match err.raw_os_error() {
                Some(11) | Some(35) => TryLock::Contended,
                _ => TryLock::Failed,
            }
        }
    }

    #[cfg(windows)]
    pub fn try_lock(file: &File) -> TryLock {
        // Win32 LockFileEx: LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY
        // gives the same atomic non-blocking exclusive acquisition. Lock one
        // byte at offset 0; ownership is released by UnlockFileEx/CloseHandle
        // and automatically by the kernel on process exit.
        #[repr(C)]
        struct Overlapped {
            internal: usize,
            internal_high: usize,
            offset: u32,
            offset_high: u32,
            h_event: usize,
        }
        extern "system" {
            fn LockFileEx(
                h_file: *mut std::ffi::c_void,
                dw_flags: u32,
                dw_reserved: u32,
                n_number_of_bytes_to_lock: u32,
                n_number_of_bytes_to_lock_high: u32,
                lp_overlapped: *mut Overlapped,
            ) -> i32;
        }
        const LOCKFILE_EXCLUSIVE_LOCK: u32 = 0x0000_0002;
        const LOCKFILE_FAIL_IMMEDIATELY: u32 = 0x0000_0001;
        let mut overlapped = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0,
            h_event: 0,
        };
        // SAFETY: the raw handle is alive for this call; OVERLAPPED is
        // zero-initialised and lives until LockFileEx returns.
        let ok = unsafe {
            LockFileEx(
                file.as_raw_handle() as *mut std::ffi::c_void,
                LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
                0,
                1,
                0,
                &mut overlapped,
            )
        };
        if ok != 0 {
            TryLock::Acquired
        } else {
            let err = std::io::Error::last_os_error();
            // ERROR_LOCK_VIOLATION=33 / ERROR_IO_PENDING=997 both mean a
            // contender already holds the region.
            match err.raw_os_error() {
                Some(33) | Some(997) => TryLock::Contended,
                _ => TryLock::Failed,
            }
        }
    }
}

/// One real observation, assembled only from the publication and the daemon's
/// own `system.getStatus` result. The field set is frozen for TASK-I1.1-003.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorSnapshot {
    pub instance_id: String,
    pub pid: u32,
    pub parent_pid: u32,
    pub heartbeat_seq: u64,
    pub heartbeat_at: String,
    pub started_at: String,
    pub uptime_ms: u64,
    pub reason: String,
    pub scan_state: String,
    pub daemon_state: String,
    pub correlation_id: String,
}

/// Decision tokens a supervisor implementation returns to its caller.
///
/// The vocabulary was frozen by 017 and is unchanged; 003 fills the internals
/// with real lock/publication/IPC evidence without changing desktop call sites.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InstanceDecision {
    Attach { instance_id: String },
    StartNew,
    AlreadyRunning { instance_id: String },
    Stale { instance_id: String },
    Unavailable { reason: String },
}

/// What the last publication says about a crash. `detected` is conservative:
/// stale heartbeat, identity mismatch and unreachable loopback are crash
/// candidates; "no file" and an explicit shutdown are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashStatus {
    pub detected: bool,
    pub reason: String,
    pub instance_id: Option<String>,
    pub heartbeat_at: Option<String>,
    pub correlation_id: String,
}

/// The two contract shutdown modes. Start-Reconnect is *not* a fourth core
/// entry: callers combine `ForceAfterConfirmation` with the next getStatus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownMode {
    Graceful,
    ForceAfterConfirmation,
}

impl ShutdownMode {
    /// Wire spelling from `contracts/ipc.schema.json#$defs/ShutdownRequest`.
    pub fn as_wire(self) -> &'static str {
        match self {
            Self::Graceful => "graceful",
            Self::ForceAfterConfirmation => "force_after_confirmation",
        }
    }

    /// Parse a wire value without guessing: anything else is rejected.
    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "graceful" => Some(Self::Graceful),
            "force_after_confirmation" => Some(Self::ForceAfterConfirmation),
            _ => None,
        }
    }
}

/// Real reply to a shutdown request. All three values come from the daemon's
/// own result and the command correlation id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownOutcome {
    pub state: String,
    pub message: String,
    pub correlation_id: String,
}

/// Wire-stable crash-evidence tokens for TASK-I1.1-003 (WP-002).
///
/// These are additive: the existing [`CrashStatus::reason`] string carries the
/// same values, so a Diagnostics client needs no schema change to render them.
/// None of these tokens is derived from a token, password or private content.
pub mod crash_reason {
    pub const NO_RUNTIME_FILE: &str = "no_runtime_file";
    pub const HEARTBEAT_STALE: &str = "heartbeat_stale";
    pub const SHUTDOWN_COMPLETED: &str = "shutdown_completed";
    pub const IDENTITY_MISMATCH: &str = "identity_mismatch";
    pub const DAEMON_UNREACHABLE: &str = "daemon_unreachable";
    pub const OK: &str = "ok";
}

/// Typed reason for the rigorous crash-evidence probe. A reason is crash
/// evidence only when a real, once-live daemon can no longer be confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CrashReason {
    NoRuntimeFile,
    HeartbeatStale,
    ShutdownCompleted,
    IdentityMismatch,
    DaemonUnreachable,
    Ok,
}

impl CrashReason {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::NoRuntimeFile => crash_reason::NO_RUNTIME_FILE,
            Self::HeartbeatStale => crash_reason::HEARTBEAT_STALE,
            Self::ShutdownCompleted => crash_reason::SHUTDOWN_COMPLETED,
            Self::IdentityMismatch => crash_reason::IDENTITY_MISMATCH,
            Self::DaemonUnreachable => crash_reason::DAEMON_UNREACHABLE,
            Self::Ok => crash_reason::OK,
        }
    }

    /// A stopped daemon is not a crash, and "no publication" is not evidence
    /// that a daemon ever ran. Stale/mismatch/unreachable are the only tokens
    /// that may set `detected`.
    pub fn detected(self) -> bool {
        matches!(
            self,
            Self::HeartbeatStale | Self::IdentityMismatch | Self::DaemonUnreachable
        )
    }

    /// Only a confirmed real loopback reply may be reported healthy.
    pub fn is_healthy(self) -> bool {
        matches!(self, Self::Ok)
    }
}

/// Rigorous crash evidence (additive to the 017-frozen [`CrashStatus`]).
///
/// Every identity field is copied from the real publication; `reason` is the
/// outcome of a real loopback probe when the publication is still fresh. No
/// value here is invented, and the correlation id is always preserved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashEvidence {
    pub reason: CrashReason,
    pub detected: bool,
    pub instance_id: Option<String>,
    pub pid: Option<u32>,
    pub heartbeat_seq: Option<u64>,
    pub heartbeat_at: Option<String>,
    pub correlation_id: String,
}

/// Stable error vocabulary. `code` is safe to expose over IPC; `reason` never
/// carries a token, password or private reasoning content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorError {
    pub code: String,
    pub reason: String,
    pub retryable: bool,
    pub correlation_id: String,
}

impl fmt::Display for SupervisorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} ({})",
            self.code, self.reason, self.correlation_id
        )
    }
}

impl std::error::Error for SupervisorError {}

/// Owner record inside `runtime_dir/daemon.lock`.
///
/// Only identity and liveness fields are stored: never a token, password,
/// socket address or private reasoning content. The schema is checked on read
/// so a corrupt or foreign file fails closed instead of being guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceLockRecord {
    pub schema: String,
    pub instance_id: String,
    pub pid: u32,
    pub heartbeat_at: String,
    pub heartbeat_ms: u64,
}

/// Cross-process mutex held by one real `--daemon` process.
///
/// Ownership is the OS advisory lock on the stable `runtime_dir/daemon.lock`
/// inode, held on this struct's own file descriptor for its whole lifetime.
/// The kernel arbitrates acquisition atomically (`flock`/`LockFileEx`), so no
/// check-then-rename/remove race exists. A dead owner releases the lock
/// automatically, including after `kill -9`; a successor acquires the same
/// inode without ever renaming or deleting another owner's file. `refresh`
/// rewrites the heartbeat only while this descriptor still holds the lock,
/// and `release` drops ownership atomically by closing it. The JSON record
/// (`instance_id`, `pid`, heartbeat) is informational evidence only; a live
/// owner refuses contenders with one syscall, never by trusting file contents.
pub struct InstanceLock {
    dir: PathBuf,
    path: PathBuf,
    instance_id: String,
    pid: u32,
    /// The locked descriptor. Ownership ends when the inner `File` is dropped;
    /// `Mutex<Option<_>>` lets `release(&self)` consume it exactly once.
    file: Mutex<Option<File>>,
}

impl fmt::Debug for InstanceLock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstanceLock")
            .field("dir", &self.dir)
            .field("path", &self.path)
            .field("instance_id", &self.instance_id)
            .field("pid", &self.pid)
            .finish_non_exhaustive()
    }
}

fn lock_path(dir: &Path) -> PathBuf {
    dir.join(INSTANCE_LOCK_FILE)
}

fn encode_lock(record: &InstanceLockRecord) -> String {
    format!(
        concat!(
            "{{\"schema\":{},\"instance_id\":{},\"pid\":{},",
            "\"heartbeat_at\":{},\"heartbeat_ms\":{}}}"
        ),
        quote(&record.schema),
        quote(&record.instance_id),
        record.pid,
        quote(&record.heartbeat_at),
        record.heartbeat_ms,
    )
}

fn lock_string(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<String, SupervisorError> {
    object
        .get(key)
        .and_then(Json::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            error(
                "INSTANCE_LOCK_CORRUPT",
                format!("{}: {key}", lock_reason::CORRUPT),
                false,
                cid,
            )
        })
}

fn lock_u64(object: &BTreeMap<String, Json>, key: &str, cid: &str) -> Result<u64, SupervisorError> {
    object.get(key).and_then(Json::as_u64).ok_or_else(|| {
        error(
            "INSTANCE_LOCK_CORRUPT",
            format!("{}: {key}", lock_reason::CORRUPT),
            false,
            cid,
        )
    })
}

fn parse_lock(raw: &str, cid: &str) -> Result<InstanceLockRecord, SupervisorError> {
    let parsed = JsonParser::parse(raw)
        .map_err(|_| error("INSTANCE_LOCK_CORRUPT", lock_reason::CORRUPT, false, cid))?;
    let object = parsed
        .as_object()
        .ok_or_else(|| error("INSTANCE_LOCK_CORRUPT", lock_reason::CORRUPT, false, cid))?;
    let schema = lock_string(object, "schema", cid)?;
    if schema != INSTANCE_LOCK_SCHEMA {
        return Err(error(
            "INSTANCE_LOCK_CORRUPT",
            lock_reason::CORRUPT,
            false,
            cid,
        ));
    }
    let pid = u32::try_from(lock_u64(object, "pid", cid)?)
        .map_err(|_| error("INSTANCE_LOCK_CORRUPT", lock_reason::CORRUPT, false, cid))?;
    Ok(InstanceLockRecord {
        schema,
        instance_id: lock_string(object, "instance_id", cid)?,
        pid,
        heartbeat_at: lock_string(object, "heartbeat_at", cid)?,
        heartbeat_ms: lock_u64(object, "heartbeat_ms", cid)?,
    })
}

fn read_lock(dir: &Path, cid: &str) -> Result<Option<InstanceLockRecord>, SupervisorError> {
    let raw = match fs::read_to_string(lock_path(dir)) {
        Ok(raw) => raw,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => {
            return Err(error(
                "INSTANCE_LOCK_UNAVAILABLE",
                lock_reason::UNAVAILABLE,
                false,
                cid,
            ))
        }
    };
    Ok(Some(parse_lock(&raw, cid)?))
}

fn lock_is_stale(record: &InstanceLockRecord) -> bool {
    now_ms().saturating_sub(record.heartbeat_ms) > HEARTBEAT_STALE_MS
}

/// UTC RFC3339 timestamp for a millisecond epoch value, using only `std`.
fn rfc3339_from_ms(ms: u64) -> String {
    let seconds = ms / 1_000;
    let millis = ms % 1_000;
    let days = (seconds / 86_400) as i64;
    let within_day = seconds % 86_400;
    let hour = within_day / 3_600;
    let minute = (within_day / 60) % 60;
    let second = within_day % 60;
    // Howard Hinnant's civil-from-days algorithm, valid for epoch timestamps.
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

impl InstanceLock {
    fn record(instance_id: &str, pid: u32) -> InstanceLockRecord {
        let heartbeat_ms = now_ms();
        InstanceLockRecord {
            schema: INSTANCE_LOCK_SCHEMA.to_string(),
            instance_id: instance_id.to_string(),
            pid,
            heartbeat_at: rfc3339_from_ms(heartbeat_ms),
            heartbeat_ms,
        }
    }

    fn identity_matches(&self, record: &InstanceLockRecord) -> bool {
        record.instance_id == self.instance_id && record.pid == self.pid
    }

    /// Read the record from the descriptor we hold, never by reopening the
    /// path: a path-based read could observe a different inode after an
    /// unlink/recreate and would reintroduce the very race we removed.
    fn read_held(file: &mut File, cid: &str) -> Result<InstanceLockRecord, SupervisorError> {
        let mut raw = String::new();
        file.seek(SeekFrom::Start(0))
            .map_err(|_| error("INSTANCE_LOCK_CORRUPT", lock_reason::CORRUPT, false, cid))?;
        file.read_to_string(&mut raw)
            .map_err(|_| error("INSTANCE_LOCK_CORRUPT", lock_reason::CORRUPT, false, cid))?;
        parse_lock(&raw, cid)
    }

    fn write_held(file: &mut File, bytes: &str, cid: &str) -> Result<(), SupervisorError> {
        file.set_len(0).map_err(|_| {
            error(
                "INSTANCE_LOCK_UNAVAILABLE",
                lock_reason::UNAVAILABLE,
                false,
                cid,
            )
        })?;
        file.seek(SeekFrom::Start(0)).map_err(|_| {
            error(
                "INSTANCE_LOCK_UNAVAILABLE",
                lock_reason::UNAVAILABLE,
                false,
                cid,
            )
        })?;
        file.write_all(bytes.as_bytes()).map_err(|_| {
            error(
                "INSTANCE_LOCK_UNAVAILABLE",
                lock_reason::UNAVAILABLE,
                false,
                cid,
            )
        })?;
        file.sync_all().map_err(|_| {
            error(
                "INSTANCE_LOCK_UNAVAILABLE",
                lock_reason::UNAVAILABLE,
                false,
                cid,
            )
        })
    }

    /// Atomically acquire OS-owned exclusivity on the stable lock inode.
    ///
    /// The kernel arbitrates the `flock`/`LockFileEx` attempt in one syscall:
    /// either this descriptor owns the lock or exactly one current owner does.
    /// There is no check-then-rename/remove and no tombstone. A killed owner
    /// releases automatically, so recovery needs no stale record heuristics —
    /// only a live-publication cross-check to close the force-restart window.
    pub fn acquire(dir: &Path, instance_id: &str, cid: &str) -> Result<Self, SupervisorError> {
        validate_cid(cid)?;
        let path = lock_path(dir);
        fs::create_dir_all(dir).map_err(|_| {
            error(
                "INSTANCE_LOCK_UNAVAILABLE",
                lock_reason::UNAVAILABLE,
                false,
                cid,
            )
        })?;
        // One stable inode per runtime dir. `create(true)` (not `create_new`)
        // means every contender opens the *same* file so the advisory lock is
        // the single atomic decision point.
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|_| {
                error(
                    "INSTANCE_LOCK_UNAVAILABLE",
                    lock_reason::UNAVAILABLE,
                    false,
                    cid,
                )
            })?;
        match os_lock::try_lock(&file) {
            os_lock::TryLock::Acquired => {}
            os_lock::TryLock::Contended => {
                return Err(error(
                    "INSTANCE_ALREADY_RUNNING",
                    lock_reason::HELD,
                    false,
                    cid,
                ))
            }
            os_lock::TryLock::Failed => {
                return Err(error(
                    "INSTANCE_LOCK_UNAVAILABLE",
                    lock_reason::UNAVAILABLE,
                    false,
                    cid,
                ))
            }
        }

        // We now hold the lock. Inspect the previous record (if any) and the
        // publication for cross-source consistency. This is evidence only;
        // ownership itself is already decided by the syscall above.
        let previous = match Self::read_held(&mut file, cid) {
            Ok(record) => Some(record),
            Err(failure)
                if failure.code == "INSTANCE_LOCK_CORRUPT" && Self::file_is_empty(&file) =>
            {
                None
            }
            Err(failure) => {
                drop(file);
                return Err(failure);
            }
        };
        // We hold the OS lock, so the kernel has proved the previous owner is
        // dead — even if its last heartbeat looks fresh (kill -9 leaves no
        // stopped publication). The record is only cross-source evidence:
        // a publication naming a *different* owner fails closed, while one
        // matching the dead owner's lock may be adopted by the successor.
        // SEC2-03's live-restart window is closed in daemon.rs: a live owner
        // keeps the OS lock until real process exit, so a free lock is never
        // observable while another process is still running.
        match read_publication(dir, cid) {
            Ok(publication) => {
                if let Some(ref record) = previous {
                    if publication.instance_id != record.instance_id
                        || publication.pid != record.pid
                    {
                        drop(file);
                        return Err(error(
                            "INSTANCE_LOCK_CORRUPT",
                            lock_reason::IDENTITY_MISMATCH,
                            false,
                            cid,
                        ));
                    }
                } else if !publication.stopped && !is_stale(&publication) {
                    // No lock record but a live publication: never guess.
                    drop(file);
                    return Err(error(
                        "INSTANCE_ALREADY_RUNNING",
                        lock_reason::LIVE_PUBLICATION,
                        false,
                        cid,
                    ));
                }
            }
            Err(failure) if failure.code == "NO_PUBLICATION" => {}
            Err(failure) => {
                drop(file);
                return Err(failure);
            }
        }

        let record = Self::record(instance_id, std::process::id());
        let bytes = encode_lock(&record);
        if let Err(failure) = Self::write_held(&mut file, &bytes, cid) {
            drop(file);
            return Err(failure);
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            path,
            instance_id: instance_id.to_string(),
            pid: std::process::id(),
            file: Mutex::new(Some(file)),
        })
    }

    fn file_is_empty(file: &File) -> bool {
        file.metadata().map(|m| m.len() == 0).unwrap_or(false)
    }

    /// Refresh the owner heartbeat through the held descriptor. The kernel
    /// still owns the lock, so no other process can replace this record while
    /// we write; a corrupted/foreign record fails closed.
    pub fn refresh(&self, cid: &str) -> Result<(), SupervisorError> {
        validate_cid(cid)?;
        let mut guard = self
            .file
            .lock()
            .map_err(|_| error("INSTANCE_LOCK_LOST", lock_reason::UNAVAILABLE, false, cid))?;
        let file = guard.as_mut().ok_or_else(|| {
            error(
                "INSTANCE_LOCK_LOST",
                lock_reason::IDENTITY_MISMATCH,
                false,
                cid,
            )
        })?;
        if !self.identity_matches(&Self::read_held(file, cid)?) {
            return Err(error(
                "INSTANCE_LOCK_LOST",
                lock_reason::IDENTITY_MISMATCH,
                false,
                cid,
            ));
        }
        let bytes = encode_lock(&Self::record(&self.instance_id, self.pid));
        Self::write_held(file, &bytes, cid)?;
        match Self::read_held(file, cid) {
            Ok(current) if self.identity_matches(&current) => Ok(()),
            _ => Err(error(
                "INSTANCE_LOCK_LOST",
                lock_reason::IDENTITY_MISMATCH,
                false,
                cid,
            )),
        }
    }

    /// Release OS-owned exclusivity atomically by dropping the held descriptor
    /// while it still holds the lock. Only this owner can do it: a foreign
    /// handle cannot reach this descriptor, and path-based unlink/rename of a
    /// newer owner's file is never performed. The lock file is removed under
    /// the held lock to preserve the observable "no lock after shutdown"
    /// contract; a successor then creates a fresh stable inode.
    pub fn release(&self, cid: &str) -> Result<(), SupervisorError> {
        validate_cid(cid)?;
        let mut guard = self
            .file
            .lock()
            .map_err(|_| error("INSTANCE_LOCK_LOST", lock_reason::UNAVAILABLE, false, cid))?;
        let Some(mut file) = guard.take() else {
            return Ok(()); // idempotent: ownership already dropped
        };
        let result = (|| {
            match Self::read_held(&mut file, cid) {
                Ok(owner) if self.identity_matches(&owner) => {}
                Ok(_) => {
                    return Err(error(
                        "INSTANCE_LOCK_LOST",
                        lock_reason::IDENTITY_MISMATCH,
                        false,
                        cid,
                    ))
                }
                Err(failure) => return Err(failure),
            }
            match fs::remove_file(&self.path) {
                Ok(()) => Ok(()),
                Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(_) => Err(error(
                    "INSTANCE_LOCK_UNAVAILABLE",
                    lock_reason::UNAVAILABLE,
                    false,
                    cid,
                )),
            }
        })();
        // Dropping the locked File is the atomic ownership release; it happens
        // on every path, including a foreign-record error.
        drop(file);
        result
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The three-entry seam. TASK-I1.1-003 may add methods additively but must not
/// change these signatures; desktop's bridge is compiled against this trait.
pub trait SupervisorApi: Send + Sync {
    /// Single-instance decision plus one real health snapshot.
    fn probe_instance(&self, correlation_id: &str) -> Result<SupervisorSnapshot, SupervisorError>;
    /// Read crash evidence from the real publication without respawning.
    fn read_crash_status(&self, correlation_id: &str) -> Result<CrashStatus, SupervisorError>;
    /// Forward `system.shutdown` in one of the two contractual modes.
    fn graceful_shutdown(
        &self,
        correlation_id: &str,
        mode: ShutdownMode,
    ) -> Result<ShutdownOutcome, SupervisorError>;
}

/// Baseline implementation: real lock file + real publication + real loopback.
///
/// TASK-I1.1-003 lifecycle rule (WP-001/WP-003): the cross-process mutex is
/// [`InstanceLock`] (`runtime_dir/daemon.lock`), taken atomically by the real
/// `--daemon` process before it binds or publishes, and refreshed after every
/// successful publication. `daemon.json` remains the discovery/health channel.
/// A lock is never fabricated here: its owner `instance_id`/`pid`/heartbeat
/// must agree with the publication and the loopback reply, otherwise the
/// decision fails closed. `shutdown_gate` only serialises decisions inside
/// this process so two concurrent callers cannot both forward a stop.
pub struct RealDaemonSupervisor {
    runtime_dir: PathBuf,
    shutdown_gate: Mutex<Option<ShutdownMemo>>,
}

/// In-process record of a shutdown this supervisor actually accepted. It is
/// keyed by the *real* publication `instance_id`, so a later, genuinely new
/// daemon instance can still be stopped; it is never a fabricated identity.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShutdownMemo {
    instance_id: String,
}

impl RealDaemonSupervisor {
    pub fn new(runtime_dir: impl Into<PathBuf>) -> Self {
        Self {
            runtime_dir: runtime_dir.into(),
            shutdown_gate: Mutex::new(None),
        }
    }

    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }
}

#[derive(Debug, Clone)]
struct Publication {
    instance_id: String,
    pid: u32,
    parent_pid: u32,
    port: u16,
    token: String,
    started_at: String,
    heartbeat_seq: u64,
    heartbeat_at: String,
    updated_at_ms: u64,
    stopped: bool,
}

fn error(code: &str, reason: impl Into<String>, retryable: bool, cid: &str) -> SupervisorError {
    SupervisorError {
        code: code.to_string(),
        reason: reason.into(),
        retryable,
        correlation_id: cid.to_string(),
    }
}

fn validate_cid(cid: &str) -> Result<(), SupervisorError> {
    if (8..=128).contains(&cid.len()) {
        Ok(())
    } else {
        Err(error(
            "IPC_INVALID_ARGUMENT",
            "correlation_id must be 8..=128 characters",
            false,
            cid,
        ))
    }
}

/// Additive, frozen diagnostic vocabulary (contract stays 1.6.0).
///
/// Every log line produced by Desktop/Daemon/Host uses these key names. Values
/// are either ids generated by the process, stable reason tokens or bounded
/// counters — never a token, password or private reasoning value.
pub mod log_schema {
    pub const VERSION: &str = "maestro.log/1.6.0";
    pub const CORRELATION_ID: &str = "correlation_id";
    pub const CAUSATION_ID: &str = "causation_id";
}

/// The only stages for which a causation id may be derived. A stage is a
/// stable token, not free-form text, so a log cannot smuggle arbitrary data.
pub mod causation_stage {
    pub const COMMAND: &str = "command";
    pub const EVENT: &str = "event";
    pub const ATTEMPT: &str = "attempt";
    pub const HOST: &str = "host";

    pub const ALL: [&str; 4] = [COMMAND, EVENT, ATTEMPT, HOST];
}

/// Deterministic, dependency-free 64-bit FNV-1a. Only used to shorten an
/// already validated correlation id into a bounded causation token; it is not
/// a security primitive and never sees a credential.
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Derive a stable causation id from an already validated correlation id.
///
/// Reuses [`validate_cid`] rather than introducing a second id generator. The
/// original cid is still written beside the causation id in every log line, so
/// an operator can trace a Host/Attempt line back to the originating UI
/// command without reversing the hash.
pub fn causation_id(correlation_id: &str, stage: &str) -> Result<String, SupervisorError> {
    validate_cid(correlation_id)?;
    if !causation_stage::ALL.contains(&stage) {
        return Err(error(
            "IPC_INVALID_ARGUMENT",
            "causation stage is not one of command|event|attempt|host",
            false,
            correlation_id,
        ));
    }
    let hash = fnv1a_64(format!("{correlation_id}\0{stage}").as_bytes());
    Ok(format!("cause-{stage}-{hash:016x}"))
}

/// Non-panicking form for log builders. An invalid id becomes an explicit
/// placeholder; it is never echoed into the line.
pub fn causation_id_or_placeholder(correlation_id: &str, stage: &str) -> String {
    causation_id(correlation_id, stage).unwrap_or_else(|_| format!("cause-{stage}-unavailable"))
}

/// Additive suffix for log lines that already carry `correlation_id=...`.
/// Field order is fixed so byte-for-byte reconciliation is possible.
pub fn diagnostic_fields(correlation_id: &str, stage: &str) -> String {
    format!(
        "log_schema={} {}={}",
        log_schema::VERSION,
        log_schema::CAUSATION_ID,
        causation_id_or_placeholder(correlation_id, stage)
    )
}

/// Complete field set for lifecycle/Host lines that have no earlier cid field.
pub fn correlation_fields(correlation_id: &str, stage: &str) -> String {
    format!(
        "{}={} {}",
        log_schema::CORRELATION_ID,
        correlation_id,
        diagnostic_fields(correlation_id, stage)
    )
}

fn contains_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let haystack = haystack.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    haystack.find(&needle)
}

/// Redact credential-looking key/value pairs and control characters before a
/// line is written. This is defence in depth: call sites only pass stable
/// tokens and ids, but a future error string must not be able to leak a value.
pub fn sanitize_log_line(line: &str) -> String {
    let flat = line.replace(['\r', '\n'], " ");
    // Bearer values are stripped first so a surrounding `authorization=` key
    // cannot consume the marker and leave the credential behind.
    let mut redacted = flat;
    let mut bearer_search_from = 0usize;
    while let Some(offset) = contains_case_insensitive(&redacted[bearer_search_from..], "bearer ") {
        let index = bearer_search_from + offset;
        let value_start = index + "bearer ".len();
        let after = &redacted[value_start..];
        let skip = after
            .find(|character: char| character.is_whitespace() || character == ',')
            .unwrap_or(after.len());
        redacted.replace_range(value_start..value_start + skip, "[REDACTED]");
        // Continue after the replacement; the marker text must not match again.
        bearer_search_from = value_start + "[REDACTED]".len();
    }
    for key in [
        "token",
        "secret",
        "password",
        "api_key",
        "credential",
        "private_reasoning",
        "authorization",
    ] {
        for marker in [format!("{key}="), format!("{key}:"), format!("\"{key}\":")] {
            let mut search_from = 0usize;
            while let Some(offset) = contains_case_insensitive(&redacted[search_from..], &marker) {
                let index = search_from + offset;
                let end = index + marker.len();
                let after = &redacted[end..];
                let trimmed = after.trim_start_matches([' ', '\t']);
                let leading = after.len() - trimmed.len();
                // Consume the separator, quotes and the whole value; otherwise
                // `password: <secret>` would keep the value behind.
                let skip = if let Some(stripped) = trimmed.strip_prefix('"') {
                    leading + 1 + stripped.find('"').unwrap_or(stripped.len())
                } else {
                    leading
                        + trimmed
                            .find(|character: char| {
                                character.is_whitespace() || matches!(character, ',' | '}' | ']')
                            })
                            .unwrap_or(trimmed.len())
                };
                let replacement = format!("{marker}[REDACTED]");
                let replacement_len = replacement.len();
                redacted.replace_range(index..end, &replacement);
                // Remove the original value, then continue *after* the new
                // marker: the marker text itself must not be matched again.
                let redacted_end = end + "[REDACTED]".len();
                redacted.replace_range(redacted_end..redacted_end + skip, "");
                search_from = index + replacement_len;
            }
        }
    }
    redacted
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

fn is_stale(publication: &Publication) -> bool {
    now_ms().saturating_sub(publication.updated_at_ms) > HEARTBEAT_STALE_MS
}

fn required_string(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<String, SupervisorError> {
    object
        .get(key)
        .and_then(Json::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            error(
                "PROTOCOL_ERROR",
                format!("result field {key} is not a string"),
                false,
                cid,
            )
        })
}

fn required_u64(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<u64, SupervisorError> {
    object.get(key).and_then(Json::as_u64).ok_or_else(|| {
        error(
            "PROTOCOL_ERROR",
            format!("result field {key} is not a non-negative integer"),
            false,
            cid,
        )
    })
}

fn publication_string(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<String, SupervisorError> {
    object
        .get(key)
        .and_then(Json::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            error(
                "RUNTIME_FILE_CORRUPT",
                format!("publication field {key} is not a string"),
                false,
                cid,
            )
        })
}

fn publication_u64(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<u64, SupervisorError> {
    object.get(key).and_then(Json::as_u64).ok_or_else(|| {
        error(
            "RUNTIME_FILE_CORRUPT",
            format!("publication field {key} is not a non-negative integer"),
            false,
            cid,
        )
    })
}

fn read_publication(dir: &Path, cid: &str) -> Result<Publication, SupervisorError> {
    let raw = fs::read_to_string(dir.join(RUNTIME_FILE)).map_err(|cause| match cause.kind() {
        std::io::ErrorKind::NotFound => error("NO_PUBLICATION", "no daemon publication", true, cid),
        _ => error(
            "RUNTIME_FILE_CORRUPT",
            "daemon publication cannot be read",
            false,
            cid,
        ),
    })?;
    let parsed = JsonParser::parse(&raw).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "daemon publication is not valid JSON",
            false,
            cid,
        )
    })?;
    let object = parsed.as_object().ok_or_else(|| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "daemon publication must be an object",
            false,
            cid,
        )
    })?;
    let schema = publication_string(object, "schema", cid)?;
    if schema != RUNTIME_SCHEMA {
        return Err(error(
            "RUNTIME_SCHEMA_UNSUPPORTED",
            "daemon publication schema is not supported",
            false,
            cid,
        ));
    }
    let pid = u32::try_from(publication_u64(object, "pid", cid)?).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "publication pid exceeds u32",
            false,
            cid,
        )
    })?;
    let parent_pid = u32::try_from(publication_u64(object, "parent_pid", cid)?).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "publication parent_pid exceeds u32",
            false,
            cid,
        )
    })?;
    let port = u16::try_from(publication_u64(object, "port", cid)?).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "publication port exceeds u16",
            false,
            cid,
        )
    })?;
    let stopped = object
        .get("stopped")
        .and_then(Json::as_bool)
        .ok_or_else(|| {
            error(
                "RUNTIME_FILE_CORRUPT",
                "publication stopped flag is not a boolean",
                false,
                cid,
            )
        })?;
    Ok(Publication {
        instance_id: publication_string(object, "instance_id", cid)?,
        pid,
        parent_pid,
        port,
        // The token is read only to authenticate the real loopback frame. It is
        // never returned, logged, or included in an error message.
        token: publication_string(object, "token", cid)?,
        started_at: publication_string(object, "started_at", cid)?,
        heartbeat_seq: publication_u64(object, "heartbeat_seq", cid)?,
        heartbeat_at: publication_string(object, "heartbeat_at", cid)?,
        updated_at_ms: publication_u64(object, "updated_at_ms", cid)?,
        stopped,
    })
}

fn already_stopped(reason: &str, cid: &str) -> ShutdownOutcome {
    ShutdownOutcome {
        state: "ALREADY_STOPPED".to_string(),
        message: format!("daemon is not running ({reason})"),
        correlation_id: cid.to_string(),
    }
}

impl RealDaemonSupervisor {
    /// One strict JSON-RPC frame over the daemon's real loopback channel.
    fn call_loopback(
        &self,
        cid: &str,
        method: &str,
        mode: Option<ShutdownMode>,
    ) -> Result<BTreeMap<String, Json>, SupervisorError> {
        validate_cid(cid)?;
        let publication = read_publication(&self.runtime_dir, cid)?;
        let params = match mode {
            None => "{}".to_string(),
            Some(mode) => format!(
                "{{\"mode\":{},\"idempotency_key\":{}}}",
                quote(mode.as_wire()),
                quote(cid)
            ),
        };
        let frame = format!(
            "{{\"auth\":{},\"request\":{{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":{},\"params\":{}}}}}",
            quote(&publication.token),
            quote(cid),
            quote(method),
            params
        );

        let address = SocketAddr::from(([127, 0, 0, 1], publication.port));
        let stream = TcpStream::connect_timeout(&address, PROBE_TIMEOUT).map_err(|_| {
            error(
                "DAEMON_UNREACHABLE",
                "loopback daemon did not accept the connection",
                true,
                cid,
            )
        })?;
        let _ = stream.set_read_timeout(Some(PROBE_TIMEOUT));
        let _ = stream.set_write_timeout(Some(PROBE_TIMEOUT));
        let mut writer = stream.try_clone().map_err(|_| {
            error(
                "DAEMON_UNREACHABLE",
                "loopback channel could not be cloned",
                true,
                cid,
            )
        })?;
        let mut reader = BufReader::new(stream);
        let mut payload = frame;
        payload.push('\n');
        writer
            .write_all(payload.as_bytes())
            .and_then(|()| writer.flush())
            .map_err(|_| {
                error(
                    "DAEMON_UNREACHABLE",
                    "loopback daemon did not accept the frame",
                    true,
                    cid,
                )
            })?;
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => {
                return Err(error(
                    "DAEMON_UNREACHABLE",
                    "loopback daemon closed or timed out",
                    true,
                    cid,
                ))
            }
            Ok(_) => {}
        }
        let shell = JsonParser::parse(line.trim_end_matches(['\r', '\n'])).map_err(|_| {
            error(
                "PROTOCOL_ERROR",
                "loopback response is not valid JSON",
                false,
                cid,
            )
        })?;
        let response = shell
            .get("response")
            .and_then(Json::as_object)
            .ok_or_else(|| {
                error(
                    "PROTOCOL_ERROR",
                    "loopback response carries no response object",
                    false,
                    cid,
                )
            })?;
        if response.get("jsonrpc").and_then(Json::as_str) != Some("2.0")
            || response.get("id").and_then(Json::as_str) != Some(cid)
        {
            return Err(error(
                "PROTOCOL_ERROR",
                "loopback response envelope does not match the request",
                false,
                cid,
            ));
        }
        let has_result = response.contains_key("result");
        let has_error = response.contains_key("error");
        if has_result == has_error {
            return Err(error(
                "PROTOCOL_ERROR",
                "loopback response must carry exactly one of result and error",
                false,
                cid,
            ));
        }
        if has_error {
            let failure = response
                .get("error")
                .and_then(Json::as_object)
                .ok_or_else(|| {
                    error(
                        "PROTOCOL_ERROR",
                        "loopback error is not an object",
                        false,
                        cid,
                    )
                })?;
            let code = failure
                .get("code")
                .and_then(Json::as_str)
                .unwrap_or("IPC_ERROR")
                .to_string();
            let reason = failure
                .get("message")
                .and_then(Json::as_str)
                .unwrap_or("daemon rejected the call")
                .to_string();
            let retryable = failure
                .get("retryable")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            return Err(SupervisorError {
                code,
                reason,
                retryable,
                correlation_id: cid.to_string(),
            });
        }
        response
            .get("result")
            .and_then(Json::as_object)
            .cloned()
            .ok_or_else(|| {
                error(
                    "PROTOCOL_ERROR",
                    "loopback result is not an object",
                    false,
                    cid,
                )
            })
    }
}

/// Cross-check the two real identity sources. Both fields are required by the
/// contract's `SystemStatus`; a missing or disagreeing value fails closed.
fn verify_identity(
    publication: &Publication,
    result: &BTreeMap<String, Json>,
    cid: &str,
) -> Result<(), SupervisorError> {
    let instance_id = required_string(result, "instance_id", cid)?;
    if instance_id != publication.instance_id {
        return Err(error(
            "IDENTITY_MISMATCH",
            "publication and getStatus disagree on instance_id",
            false,
            cid,
        ));
    }
    let pid = required_u64(result, "pid", cid)?;
    if pid != u64::from(publication.pid) {
        return Err(error(
            "IDENTITY_MISMATCH",
            "publication and getStatus disagree on pid",
            false,
            cid,
        ));
    }
    Ok(())
}

fn evidence_from_publication(
    publication: &Publication,
    reason: CrashReason,
    cid: &str,
) -> CrashEvidence {
    CrashEvidence {
        reason,
        detected: reason.detected(),
        instance_id: Some(publication.instance_id.clone()),
        pid: Some(publication.pid),
        heartbeat_seq: Some(publication.heartbeat_seq),
        heartbeat_at: Some(publication.heartbeat_at.clone()),
        correlation_id: cid.to_string(),
    }
}

impl RealDaemonSupervisor {
    /// Single-instance decision (WP-001), derived from the real cross-process
    /// lock, the real atomic publication and one real loopback `system.getStatus`.
    ///
    /// * `StartNew` only when neither a lock nor a publication exists — the
    ///   real spawn is still owned by the caller, never by this read-only seam.
    /// * `AlreadyRunning` only after real identity sources agree and a real
    ///   loopback reply confirms the owner; that is the AC-01 decision that
    ///   forbids a second daemon.
    /// * `Stale` / `Unavailable` are fail-closed: never an implicit spawn.
    /// * Corrupt or cross-source-inconsistent evidence is an error, never a guess.
    pub fn instance_decision(&self, cid: &str) -> Result<InstanceDecision, SupervisorError> {
        validate_cid(cid)?;
        // Lock evidence is additive: an absent lock keeps the pre-003
        // publication-only decision for callers that have not been wired yet.
        if let Some(lock) = read_lock(&self.runtime_dir, cid)? {
            let publication = match read_publication(&self.runtime_dir, cid) {
                Ok(publication) => Some(publication),
                Err(failure) if failure.code == "NO_PUBLICATION" => None,
                Err(failure) => return Err(failure),
            };
            if let Some(attached) = publication.as_ref() {
                if attached.instance_id != lock.instance_id || attached.pid != lock.pid {
                    return Err(error(
                        "IDENTITY_MISMATCH",
                        lock_reason::IDENTITY_MISMATCH,
                        false,
                        cid,
                    ));
                }
                if attached.stopped {
                    return Ok(InstanceDecision::Unavailable {
                        reason: crash_reason::SHUTDOWN_COMPLETED.to_string(),
                    });
                }
                if is_stale(attached) {
                    if lock_is_stale(&lock) {
                        return Ok(InstanceDecision::Stale {
                            instance_id: lock.instance_id,
                        });
                    }
                    // Fresh lock but stale publication: a failed refresh must
                    // not be reported as a live daemon or as a free slot.
                    return Err(error(
                        "IDENTITY_MISMATCH",
                        lock_reason::LIVE_PUBLICATION,
                        false,
                        cid,
                    ));
                }
                if lock_is_stale(&lock) {
                    // A live publication with a stale lock is a torn window;
                    // recovery belongs to `InstanceLock::acquire`, not here.
                    return Err(error(
                        "IDENTITY_MISMATCH",
                        lock_reason::LIVE_PUBLICATION,
                        false,
                        cid,
                    ));
                }
            } else if lock_is_stale(&lock) {
                return Ok(InstanceDecision::Stale {
                    instance_id: lock.instance_id,
                });
            } else {
                // The lock is held before bind/publication during startup.
                return Ok(InstanceDecision::Unavailable {
                    reason: lock_reason::HELD.to_string(),
                });
            }
        }
        let publication = match read_publication(&self.runtime_dir, cid) {
            Ok(publication) => publication,
            Err(failure) if failure.code == "NO_PUBLICATION" => {
                return Ok(InstanceDecision::StartNew)
            }
            Err(failure) => return Err(failure),
        };
        if publication.stopped {
            return Ok(InstanceDecision::Unavailable {
                reason: crash_reason::SHUTDOWN_COMPLETED.to_string(),
            });
        }
        if is_stale(&publication) {
            return Ok(InstanceDecision::Stale {
                instance_id: publication.instance_id,
            });
        }
        let result = match self.call_loopback(cid, "system.getStatus", None) {
            Ok(result) => result,
            Err(failure)
                if failure.code == "DAEMON_UNREACHABLE" || failure.code == "IPC_UNAUTHORIZED" =>
            {
                return Ok(InstanceDecision::Unavailable {
                    reason: crash_reason::DAEMON_UNREACHABLE.to_string(),
                })
            }
            Err(failure) => return Err(failure),
        };
        verify_identity(&publication, &result, cid)?;
        Ok(InstanceDecision::AlreadyRunning {
            instance_id: publication.instance_id,
        })
    }

    /// Rigorous crash evidence (WP-002). The cheap [`SupervisorApi::read_crash_status`]
    /// gate only reads the publication; this additive method probes a fresh
    /// publication once so `identity_mismatch` and `daemon_unreachable` become
    /// explicit, fail-closed evidence instead of a silent `ok`.
    pub fn read_crash_evidence(&self, cid: &str) -> Result<CrashEvidence, SupervisorError> {
        validate_cid(cid)?;
        let publication = match read_publication(&self.runtime_dir, cid) {
            Ok(publication) => publication,
            Err(failure) if failure.code == "NO_PUBLICATION" => {
                return Ok(CrashEvidence {
                    reason: CrashReason::NoRuntimeFile,
                    detected: false,
                    instance_id: None,
                    pid: None,
                    heartbeat_seq: None,
                    heartbeat_at: None,
                    correlation_id: cid.to_string(),
                })
            }
            Err(failure) => return Err(failure),
        };
        if publication.stopped {
            return Ok(evidence_from_publication(
                &publication,
                CrashReason::ShutdownCompleted,
                cid,
            ));
        }
        if is_stale(&publication) {
            return Ok(evidence_from_publication(
                &publication,
                CrashReason::HeartbeatStale,
                cid,
            ));
        }
        let result = match self.call_loopback(cid, "system.getStatus", None) {
            Ok(result) => result,
            // A token rejection or a dead channel is the same observable fact
            // from the supervisor's side: no real daemon can be confirmed.
            Err(failure)
                if failure.code == "DAEMON_UNREACHABLE" || failure.code == "IPC_UNAUTHORIZED" =>
            {
                return Ok(evidence_from_publication(
                    &publication,
                    CrashReason::DaemonUnreachable,
                    cid,
                ))
            }
            Err(failure) => return Err(failure),
        };
        match verify_identity(&publication, &result, cid) {
            Ok(()) => Ok(evidence_from_publication(
                &publication,
                CrashReason::Ok,
                cid,
            )),
            Err(failure) if failure.code == "IDENTITY_MISMATCH" => Ok(evidence_from_publication(
                &publication,
                CrashReason::IdentityMismatch,
                cid,
            )),
            Err(failure) => Err(failure),
        }
    }
}

impl SupervisorApi for RealDaemonSupervisor {
    fn probe_instance(&self, cid: &str) -> Result<SupervisorSnapshot, SupervisorError> {
        validate_cid(cid)?;
        let publication = read_publication(&self.runtime_dir, cid)?;
        if publication.stopped {
            return Err(error("ALREADY_STOPPED", "shutdown_completed", false, cid));
        }
        if is_stale(&publication) {
            return Err(error(
                "STALE_HEARTBEAT",
                "heartbeat is older than the stale threshold",
                true,
                cid,
            ));
        }
        let result = self.call_loopback(cid, "system.getStatus", None)?;
        // Cross-check the two real sources. A mismatch or a missing contract
        // field means we cannot claim a coherent instance, so fail closed
        // instead of merging invented fields.
        verify_identity(&publication, &result, cid)?;
        Ok(SupervisorSnapshot {
            instance_id: publication.instance_id,
            pid: publication.pid,
            parent_pid: publication.parent_pid,
            heartbeat_seq: publication.heartbeat_seq,
            heartbeat_at: publication.heartbeat_at,
            started_at: publication.started_at,
            uptime_ms: required_u64(&result, "uptime_ms", cid)?,
            reason: required_string(&result, "reason", cid)?,
            scan_state: required_string(&result, "scan_state", cid)?,
            daemon_state: required_string(&result, "daemon_state", cid)?,
            correlation_id: cid.to_string(),
        })
    }

    fn read_crash_status(&self, cid: &str) -> Result<CrashStatus, SupervisorError> {
        // Project the rigorous evidence onto the 017-frozen struct. This keeps
        // the three-entry signature stable while exposing all five WP-002
        // tokens (including identity_mismatch and daemon_unreachable).
        let evidence = self.read_crash_evidence(cid)?;
        Ok(CrashStatus {
            detected: evidence.detected,
            reason: evidence.reason.as_token().to_string(),
            instance_id: evidence.instance_id,
            heartbeat_at: evidence.heartbeat_at,
            correlation_id: evidence.correlation_id,
        })
    }

    fn graceful_shutdown(
        &self,
        cid: &str,
        mode: ShutdownMode,
    ) -> Result<ShutdownOutcome, SupervisorError> {
        validate_cid(cid)?;
        // `mode` is already the frozen contract enum: only `graceful` and
        // `force_after_confirmation` can reach here. Wire-string validation
        // stays in desktop's `shutdown_via` (ShutdownMode::from_wire).
        let mut gate = self
            .shutdown_gate
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let publication = match read_publication(&self.runtime_dir, cid) {
            Ok(publication) => publication,
            Err(failure) if failure.code == "NO_PUBLICATION" => {
                return Ok(already_stopped(crash_reason::NO_RUNTIME_FILE, cid))
            }
            Err(failure) => return Err(failure),
        };
        if publication.stopped {
            return Ok(already_stopped(crash_reason::SHUTDOWN_COMPLETED, cid));
        }
        if is_stale(&publication) {
            return Ok(already_stopped(crash_reason::HEARTBEAT_STALE, cid));
        }
        // Idempotency (WP-003): an identical decision for the same real owner
        // returns ALREADY_STOPPED without forwarding a second exit. A new real
        // instance_id invalidates the memo and may legitimately be stopped.
        if gate
            .as_ref()
            .is_some_and(|memo| memo.instance_id == publication.instance_id)
        {
            return Ok(already_stopped("already_stopped_idempotent", cid));
        }
        let result = match self.call_loopback(cid, "system.shutdown", Some(mode)) {
            Ok(result) => result,
            // A process that cannot answer is already gone; never claim a
            // second exit. Force publication cleanup stays in desktop's
            // client.rs, exactly where 015 already owns it.
            Err(failure) if failure.code == "DAEMON_UNREACHABLE" => {
                return Ok(already_stopped(crash_reason::DAEMON_UNREACHABLE, cid))
            }
            Err(failure) => return Err(failure),
        };
        let outcome = ShutdownOutcome {
            state: required_string(&result, "state", cid)?,
            message: required_string(&result, "message", cid)?,
            correlation_id: cid.to_string(),
        };
        // Only a real, accepted shutdown is remembered. Errors and
        // ALREADY_STOPPED paths never create or refresh the memo.
        if outcome.state == "STOPPED" || outcome.state == "SHUTDOWN_ACCEPTED" {
            *gate = Some(ShutdownMemo {
                instance_id: publication.instance_id,
            });
        }
        Ok(outcome)
    }
}

// ---------------------------------------------------------------------------
// Minimal strict JSON reader. No external crate; no float/negative numbers,
// because every numeric contract field here is a non-negative integer.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(u64),
    Str(String),
    Obj(BTreeMap<String, Json>),
    Arr(Vec<Json>),
}

impl Json {
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(value) => Some(value),
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Num(value) => Some(*value),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Self::Obj(value) => Some(value),
            _ => None,
        }
    }

    fn get(&self, key: &str) -> Option<&Json> {
        self.as_object().and_then(|object| object.get(key))
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> JsonParser<'a> {
    fn parse(input: &'a str) -> Result<Json, String> {
        let mut parser = Self {
            bytes: input.as_bytes(),
            position: 0,
        };
        parser.whitespace();
        let value = parser.value(0)?;
        parser.whitespace();
        if parser.position != parser.bytes.len() {
            return Err("trailing JSON data".to_string());
        }
        Ok(value)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    fn next(&mut self) -> Result<u8, String> {
        let byte = self
            .peek()
            .ok_or_else(|| "unexpected end of JSON".to_string())?;
        self.position += 1;
        Ok(byte)
    }

    fn whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.position += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.next()? == byte {
            Ok(())
        } else {
            Err(format!("expected JSON byte {byte}"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_JSON_DEPTH {
            return Err("JSON nesting too deep".to_string());
        }
        self.whitespace();
        match self.peek() {
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => {
                self.expect(b'"')?;
                Ok(Json::Str(self.string()?))
            }
            Some(b't') => {
                self.literal(b"true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.literal(b"false")?;
                Ok(Json::Bool(false))
            }
            Some(b'n') => {
                self.literal(b"null")?;
                Ok(Json::Null)
            }
            Some(b'0'..=b'9') => self.number(),
            _ => Err("unsupported JSON value".to_string()),
        }
    }

    fn literal(&mut self, expected: &[u8]) -> Result<(), String> {
        for byte in expected {
            if self.next()? != *byte {
                return Err("invalid JSON literal".to_string());
            }
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.position;
        let first = self.next()?;
        if first == b'0' && matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err("leading zero in JSON number".to_string());
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.position += 1;
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E' | b'-' | b'+')) {
            return Err("non-integer JSON number".to_string());
        }
        let text = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| "invalid JSON number".to_string())?;
        text.parse::<u64>()
            .map(Json::Num)
            .map_err(|_| "JSON number exceeds u64".to_string())
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.expect(b'{')?;
        self.whitespace();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(Json::Obj(map));
        }
        loop {
            self.whitespace();
            if self.next()? != b'"' {
                return Err("object key must be a string".to_string());
            }
            let key = self.string()?;
            self.whitespace();
            self.expect(b':')?;
            let value = self.value(depth)?;
            map.insert(key, value);
            self.whitespace();
            match self.next()? {
                b',' => continue,
                b'}' => return Ok(Json::Obj(map)),
                _ => return Err("unterminated JSON object".to_string()),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, String> {
        self.expect(b'[')?;
        self.whitespace();
        let mut values = Vec::new();
        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Json::Arr(values));
        }
        loop {
            values.push(self.value(depth)?);
            self.whitespace();
            match self.next()? {
                b',' => continue,
                b']' => return Ok(Json::Arr(values)),
                _ => return Err("unterminated JSON array".to_string()),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut value = 0u32;
        for _ in 0..4 {
            let byte = self.next()?;
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a') + 10,
                b'A'..=b'F' => u32::from(byte - b'A') + 10,
                _ => return Err("invalid JSON unicode escape".to_string()),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn string(&mut self) -> Result<String, String> {
        // The opening quote has already been consumed by the caller.
        let mut output = String::new();
        loop {
            let byte = self.next()?;
            match byte {
                b'"' => return Ok(output),
                b'\\' => {
                    let escape = self.next()?;
                    match escape {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            let codepoint = if (0xd800..=0xdbff).contains(&first) {
                                if self.next()? != b'\\' || self.next()? != b'u' {
                                    return Err("missing low surrogate".to_string());
                                }
                                let second = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&second) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00)
                            } else {
                                first
                            };
                            let character = char::from_u32(codepoint)
                                .ok_or_else(|| "invalid unicode codepoint".to_string())?;
                            output.push(character);
                        }
                        _ => return Err("invalid JSON escape".to_string()),
                    }
                }
                0x00..=0x1f => return Err("unescaped control character in JSON string".to_string()),
                0x20..=0x7f => output.push(byte as char),
                _ => {
                    let width = if byte & 0xe0 == 0xc0 {
                        2
                    } else if byte & 0xf0 == 0xe0 {
                        3
                    } else if byte & 0xf8 == 0xf0 {
                        4
                    } else {
                        return Err("invalid UTF-8 lead byte".to_string());
                    };
                    let mut buffer = [0u8; 4];
                    buffer[0] = byte;
                    for slot in buffer.iter_mut().take(width).skip(1) {
                        *slot = self.next()?;
                    }
                    let text = std::str::from_utf8(&buffer[..width])
                        .map_err(|_| "invalid UTF-8 in JSON string".to_string())?;
                    output.push_str(text);
                }
            }
        }
    }
}

/// JSON string literal, used only to build the outbound transport shell.
fn quote(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\u{0008}' => output.push_str("\\b"),
            '\u{000c}' => output.push_str("\\f"),
            control if control < '\u{0020}' => {
                output.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => output.push(other),
        }
    }
    output.push('"');
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::Instant;

    struct Loopback {
        port: u16,
        requests: Arc<AtomicUsize>,
        thread: Option<JoinHandle<()>>,
    }

    impl Loopback {
        /// A real loopback listener speaking the contract transport shell.
        fn spawn(responses: &[&str]) -> Self {
            let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
            let port = listener.local_addr().expect("local_addr").port();
            // A bounded accept loop lets tests join this thread even when a
            // negative case deliberately produces no request at all.
            listener
                .set_nonblocking(true)
                .expect("nonblocking loopback listener");
            let responses: Vec<String> = responses.iter().map(|text| (*text).to_string()).collect();
            let requests = Arc::new(AtomicUsize::new(0));
            let counter = Arc::clone(&requests);
            let thread = thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(3);
                for response in responses {
                    let mut stream = loop {
                        match listener.accept() {
                            Ok((stream, _)) => break stream,
                            Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock => {
                                if Instant::now() >= deadline {
                                    return;
                                }
                                thread::sleep(Duration::from_millis(20));
                            }
                            Err(_) => return,
                        }
                    };
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut request = String::new();
                    let _ = BufReader::new(&stream).read_line(&mut request);
                    counter.fetch_add(1, Ordering::SeqCst);
                    let id = JsonParser::parse(request.trim_end_matches(['\r', '\n']))
                        .ok()
                        .and_then(|shell| {
                            shell.get("request")?.get("id")?.as_str().map(str::to_owned)
                        })
                        .unwrap_or_else(|| "cid-loopback-0001".to_string());
                    let mut payload = format!(
                        "{{\"auth\":\"loopback\",\"response\":{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}}}",
                        quote(&id), response
                    );
                    payload.push('\n');
                    if stream.write_all(payload.as_bytes()).is_err() {
                        return;
                    }
                    let _ = stream.flush();
                }
            });
            Self {
                port,
                requests,
                thread: Some(thread),
            }
        }

        fn count(&self) -> usize {
            self.requests.load(Ordering::SeqCst)
        }

        fn stop(&mut self) {
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    const STATUS_RESULT: &str = r#"{"daemon_state":"RUNNING","db_state":"READY","active_runs":0,"scan_state":"NOT_RUN","reason":"ok","instance_id":"PLACEHOLDER","pid":0,"uptime_ms":1234,"heartbeat_seq":9,"heartbeat_at":"2026-12-12T00:00:09Z","contract_version":"1.6.0"}"#;

    struct PublicationSpec {
        port: u16,
        fresh: bool,
        stopped: bool,
        instance_id: &'static str,
    }

    fn publish(dir: &Path, spec: PublicationSpec) -> (String, u32) {
        fs::create_dir_all(dir).expect("mkdir runtime");
        let pid = std::process::id();
        let updated_at_ms = if spec.fresh {
            now_ms()
        } else {
            now_ms().saturating_sub(10_000)
        };
        let raw = format!(
            concat!(
                "{{\"schema\":{},\"instance_id\":{},\"pid\":{},\"parent_pid\":{},\"session_id\":\"sess-test\",",
                "\"port\":{},\"token\":\"t0ken-literal\",\"started_at\":\"2026-12-12T00:00:00Z\",",
                "\"heartbeat_seq\":9,\"heartbeat_at\":\"2026-12-12T00:00:09Z\",",
                "\"updated_at_ms\":{},\"last_idempotency_key\":null,\"stopped\":{}}}"
            ),
            quote(RUNTIME_SCHEMA),
            quote(spec.instance_id),
            pid,
            pid.saturating_sub(1),
            spec.port,
            updated_at_ms,
            spec.stopped,
        );
        fs::write(dir.join(RUNTIME_FILE), raw).expect("write publication");
        (spec.instance_id.to_string(), pid)
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-017-supervisor-{tag}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn status_response(instance_id: &str, pid: u32) -> String {
        STATUS_RESULT
            .replace("PLACEHOLDER", instance_id)
            .replace("\"pid\":0", &format!("\"pid\":{pid}"))
    }

    fn supervisor(dir: &Path) -> RealDaemonSupervisor {
        RealDaemonSupervisor::new(dir.to_path_buf())
    }

    #[test]
    fn tc025_probe_reads_real_publication_and_real_jsonrpc_fields() {
        let dir = temp_dir("probe");
        let mut loopback =
            Loopback::spawn(&[&status_response("inst-017-probe", std::process::id())]);
        let (instance_id, pid) = publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-017-probe",
            },
        );
        let snapshot = supervisor(&dir)
            .probe_instance("cid-017-probe-00000001")
            .expect("real probe must succeed");
        assert_eq!(snapshot.instance_id, instance_id);
        assert_eq!(snapshot.pid, pid);
        assert_eq!(snapshot.pid, std::process::id());
        assert_eq!(snapshot.parent_pid, pid.saturating_sub(1));
        assert_eq!(snapshot.heartbeat_seq, 9);
        assert_eq!(snapshot.heartbeat_at, "2026-12-12T00:00:09Z");
        assert_eq!(snapshot.started_at, "2026-12-12T00:00:00Z");
        assert_eq!(snapshot.uptime_ms, 1234); // from the real getStatus frame
        assert_eq!(snapshot.reason, "ok"); // from the real getStatus frame
        assert_eq!(snapshot.scan_state, "NOT_RUN"); // from the real frame
        assert_eq!(snapshot.daemon_state, "RUNNING");
        assert_eq!(snapshot.correlation_id, "cid-017-probe-00000001");
        assert_eq!(loopback.count(), 1, "one real JSON-RPC round trip");
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_missing_and_corrupt_publications_fail_closed() {
        let dir = temp_dir("absent");
        let failure = supervisor(&dir)
            .probe_instance("cid-017-absent-00000001")
            .expect_err("no publication must be rejected");
        assert_eq!(failure.code, "NO_PUBLICATION");
        assert_eq!(failure.correlation_id, "cid-017-absent-00000001");

        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join(RUNTIME_FILE), b"{ not json").expect("corrupt");
        let failure = supervisor(&dir)
            .probe_instance("cid-017-corrupt-0000001")
            .expect_err("corrupt publication must be rejected");
        assert_eq!(failure.code, "RUNTIME_FILE_CORRUPT");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_stale_publication_is_never_reported_healthy() {
        let dir = temp_dir("stale");
        let mut loopback =
            Loopback::spawn(&[&status_response("inst-017-stale", std::process::id())]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: false,
                stopped: false,
                instance_id: "inst-017-stale",
            },
        );
        let failure = supervisor(&dir)
            .probe_instance("cid-017-stale-00000001")
            .expect_err("stale publication must not become a health snapshot");
        assert_eq!(failure.code, "STALE_HEARTBEAT");
        let crash = supervisor(&dir)
            .read_crash_status("cid-017-stale-00000002")
            .expect("crash status read");
        assert!(crash.detected);
        assert_eq!(crash.reason, "heartbeat_stale");
        // No probe was attempted against a publication we know is stale.
        assert_eq!(loopback.count(), 0);
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_unreachable_daemon_is_not_constant_health() {
        let dir = temp_dir("unreachable");
        publish(
            &dir,
            PublicationSpec {
                port: 1, // no listener in this suite
                fresh: true,
                stopped: false,
                instance_id: "inst-017-unreachable",
            },
        );
        let failure = supervisor(&dir)
            .probe_instance("cid-017-unreachable-0001")
            .expect_err("dead socket must be rejected");
        assert_eq!(failure.code, "DAEMON_UNREACHABLE");
        assert!(failure.retryable);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc106_repeated_shutdown_is_idempotent_and_stable() {
        let dir = temp_dir("shutdown");
        let stopped = r#"{"state":"STOPPED","message":"daemon stopped by system.shutdown"}"#;
        let duplicate = r#"{"state":"SHUTDOWN_ACCEPTED","message":"shutdown already accepted"}"#;
        let mut loopback = Loopback::spawn(&[stopped, duplicate]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-017-shutdown",
            },
        );
        let supervisor = supervisor(&dir);
        let first = supervisor
            .graceful_shutdown("cid-017-shutdown-00001", ShutdownMode::Graceful)
            .expect("first shutdown");
        assert_eq!(first.state, "STOPPED");
        assert_eq!(first.correlation_id, "cid-017-shutdown-00001");
        // Real --daemon publishes stopped=true after the first call. The second
        // call reads that publication and must not produce another exit.
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: true,
                instance_id: "inst-017-shutdown",
            },
        );
        let second = supervisor
            .graceful_shutdown("cid-017-shutdown-00002", ShutdownMode::Graceful)
            .expect("second shutdown is idempotent");
        assert_eq!(second.state, "ALREADY_STOPPED");
        assert_eq!(second.correlation_id, "cid-017-shutdown-00002");
        assert_eq!(loopback.count(), 1);
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_shutdown_mode_codes_do_not_drift() {
        assert_eq!(ShutdownMode::Graceful.as_wire(), "graceful");
        assert_eq!(
            ShutdownMode::ForceAfterConfirmation.as_wire(),
            "force_after_confirmation"
        );
        assert_eq!(
            ShutdownMode::from_wire("graceful"),
            Some(ShutdownMode::Graceful)
        );
        assert_eq!(
            ShutdownMode::from_wire("force_after_confirmation"),
            Some(ShutdownMode::ForceAfterConfirmation)
        );
        assert_eq!(ShutdownMode::from_wire("force"), None);
    }

    #[test]
    fn trait_object_accepts_an_alternative_implementation() {
        struct Alternative;
        impl SupervisorApi for Alternative {
            fn probe_instance(&self, cid: &str) -> Result<SupervisorSnapshot, SupervisorError> {
                Ok(SupervisorSnapshot {
                    instance_id: "inst-other".to_string(),
                    pid: 1,
                    parent_pid: 1,
                    heartbeat_seq: 1,
                    heartbeat_at: "2026-12-12T00:00:01Z".to_string(),
                    started_at: "2026-12-12T00:00:00Z".to_string(),
                    uptime_ms: 1,
                    reason: "ok".to_string(),
                    scan_state: "NOT_RUN".to_string(),
                    daemon_state: "RUNNING".to_string(),
                    correlation_id: cid.to_string(),
                })
            }
            fn read_crash_status(&self, cid: &str) -> Result<CrashStatus, SupervisorError> {
                Ok(CrashStatus {
                    detected: false,
                    reason: "ok".to_string(),
                    instance_id: None,
                    heartbeat_at: None,
                    correlation_id: cid.to_string(),
                })
            }
            fn graceful_shutdown(
                &self,
                cid: &str,
                _mode: ShutdownMode,
            ) -> Result<ShutdownOutcome, SupervisorError> {
                Ok(already_stopped("shutdown_completed", cid))
            }
        }
        fn use_api(api: &dyn SupervisorApi, cid: &str) -> String {
            let snapshot = api.probe_instance(cid).expect("probe");
            assert!(!api.read_crash_status(cid).expect("crash").detected);
            assert_eq!(
                api.graceful_shutdown(cid, ShutdownMode::ForceAfterConfirmation)
                    .expect("shutdown")
                    .state,
                "ALREADY_STOPPED"
            );
            snapshot.instance_id
        }
        assert_eq!(
            use_api(&Alternative, "cid-017-trait-00000001"),
            "inst-other"
        );
    }

    // -----------------------------------------------------------------------
    // TASK-I1.1-003: single-instance decision, crash evidence, shutdown policy
    // -----------------------------------------------------------------------

    const CHILD_ENV: &str = "MAESTRO_I1_1_003_TEST_DAEMON";
    const CHILD_DIR_ENV: &str = "MAESTRO_I1_1_003_TEST_DIR";
    const REAL_PROC_TEST: &str =
        "supervisor::tests::tc003_real_daemon_process_publication_and_loopback";

    fn publish_raw(dir: &Path, raw: &str) {
        fs::create_dir_all(dir).expect("mkdir runtime");
        fs::write(dir.join(RUNTIME_FILE), raw).expect("write publication");
    }

    fn publish_with_token(dir: &Path, spec: PublicationSpec, token: &str) {
        let pid = std::process::id();
        let updated_at_ms = if spec.fresh {
            now_ms()
        } else {
            now_ms().saturating_sub(10_000)
        };
        let raw = format!(
            concat!(
                "{{\"schema\":{},\"instance_id\":{},\"pid\":{},\"parent_pid\":{},\"session_id\":\"sess-test\",",
                "\"port\":{},\"token\":{},\"started_at\":\"2026-12-12T00:00:00Z\",",
                "\"heartbeat_seq\":9,\"heartbeat_at\":\"2026-12-12T00:00:09Z\",",
                "\"updated_at_ms\":{},\"last_idempotency_key\":null,\"stopped\":{}}}"
            ),
            quote(RUNTIME_SCHEMA),
            quote(spec.instance_id),
            pid,
            pid.saturating_sub(1),
            spec.port,
            quote(token),
            updated_at_ms,
            spec.stopped,
        );
        publish_raw(dir, &raw);
    }

    /// A publication written by a real child OS process (not a test fixture
    /// constant): pid, port and instance id are the child's own values.
    fn child_publication(
        instance_id: &str,
        token: &str,
        pid: u32,
        port: u16,
        seq: u64,
        stopped: bool,
    ) -> String {
        format!(
            concat!(
                "{{\"schema\":{},\"instance_id\":{},\"pid\":{},\"parent_pid\":1,",
                "\"session_id\":\"sess-realproc\",\"port\":{},\"token\":{},",
                "\"started_at\":\"2026-12-12T00:00:00Z\",\"heartbeat_seq\":{},",
                "\"heartbeat_at\":\"2026-12-12T00:00:00Z\",\"updated_at_ms\":{},",
                "\"last_idempotency_key\":null,\"stopped\":{}}}"
            ),
            quote(RUNTIME_SCHEMA),
            quote(instance_id),
            pid,
            port,
            quote(token),
            seq,
            now_ms(),
            stopped,
        )
    }

    /// Minimal real daemon used by `tc003_real_daemon_process_publication_and_loopback`.
    /// It binds a real loopback port, publishes real identity, beats a real
    /// heartbeat and answers the real JSON-RPC transport shell.
    fn run_child_daemon() {
        let dir = PathBuf::from(std::env::var_os(CHILD_DIR_ENV).expect("child runtime dir"));
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("child bind");
        let port = listener.local_addr().expect("child local_addr").port();
        let pid = std::process::id();
        let instance_id = format!("inst-realproc-{pid:x}");
        let token = format!("child-token-{pid:x}");
        let file = dir.join(RUNTIME_FILE);
        let _ = fs::create_dir_all(&dir);
        fs::write(
            &file,
            child_publication(&instance_id, &token, pid, port, 1, false),
        )
        .expect("child publish");

        let deadline = Instant::now() + Duration::from_secs(8);
        let (hb_file, hb_instance, hb_token, hb_deadline) =
            (file.clone(), instance_id.clone(), token.clone(), deadline);
        thread::spawn(move || {
            let mut seq = 1u64;
            while Instant::now() < hb_deadline {
                thread::sleep(Duration::from_millis(300));
                seq = seq.saturating_add(1);
                let _ = fs::write(
                    &hb_file,
                    child_publication(&hb_instance, &hb_token, pid, port, seq, false),
                );
            }
        });

        listener.set_nonblocking(true).expect("child nonblocking");
        let mut served = 0usize;
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((stream, _)) => {
                    let mut reader = BufReader::new(stream.try_clone().expect("child clone"));
                    let mut request = String::new();
                    let _ = reader.read_line(&mut request);
                    let parsed = JsonParser::parse(request.trim_end_matches(['\r', '\n']))
                        .unwrap_or(Json::Null);
                    let id = parsed
                        .get("request")
                        .and_then(|frame| frame.get("id"))
                        .and_then(Json::as_str)
                        .unwrap_or("cid-child-fallback-001")
                        .to_string();
                    let method = parsed
                        .get("request")
                        .and_then(|frame| frame.get("method"))
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let result = if method == "system.getStatus" {
                        format!(
                            concat!(
                                "{{\"daemon_state\":\"RUNNING\",\"db_state\":\"READY\",\"active_runs\":0,",
                                "\"scan_state\":\"NOT_RUN\",\"reason\":\"ok\",\"instance_id\":{},",
                                "\"pid\":{},\"parent_pid\":1,\"uptime_ms\":1,\"heartbeat_seq\":2,",
                                "\"heartbeat_at\":\"2026-12-12T00:00:00Z\"}}"
                            ),
                            quote(&instance_id),
                            pid,
                        )
                    } else {
                        "{\"state\":\"STOPPED\",\"message\":\"child stopped\"}".to_string()
                    };
                    let mut payload = format!(
                        concat!(
                            "{{\"auth\":{},\"response\":{{\"jsonrpc\":\"2.0\",\"id\":{},",
                            "\"result\":{},\"contract_version\":\"1.6.0\"}}}}"
                        ),
                        quote(&token),
                        quote(&id),
                        result,
                    );
                    payload.push('\n');
                    let mut stream = stream;
                    let _ = stream.write_all(payload.as_bytes());
                    let _ = stream.flush();
                    served += 1;
                    if served >= 32 {
                        break;
                    }
                }
                Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    }

    #[test]
    fn tc003_crash_reason_tokens_are_wire_stable() {
        assert_eq!(CrashReason::NoRuntimeFile.as_token(), "no_runtime_file");
        assert_eq!(CrashReason::HeartbeatStale.as_token(), "heartbeat_stale");
        assert_eq!(
            CrashReason::ShutdownCompleted.as_token(),
            "shutdown_completed"
        );
        assert_eq!(
            CrashReason::IdentityMismatch.as_token(),
            "identity_mismatch"
        );
        assert_eq!(
            CrashReason::DaemonUnreachable.as_token(),
            "daemon_unreachable"
        );
        assert_eq!(CrashReason::Ok.as_token(), "ok");
        assert!(CrashReason::HeartbeatStale.detected());
        assert!(CrashReason::IdentityMismatch.detected());
        assert!(CrashReason::DaemonUnreachable.detected());
        assert!(!CrashReason::NoRuntimeFile.detected());
        assert!(!CrashReason::ShutdownCompleted.detected());
        assert!(!CrashReason::Ok.detected());
        assert!(CrashReason::Ok.is_healthy());
        assert!(!CrashReason::HeartbeatStale.is_healthy());
    }

    #[test]
    fn tc003_instance_decision_starts_new_only_with_no_publication() {
        let dir = temp_dir("decision-none");
        let decision = supervisor(&dir)
            .instance_decision("cid-003-decision-none-01")
            .expect("decision");
        assert_eq!(decision, InstanceDecision::StartNew);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_instance_decision_already_running_is_real_and_conflict_fails_closed() {
        let dir = temp_dir("decision-live");
        let response = status_response("inst-003-live", std::process::id());
        let mut loopback = Loopback::spawn(&[&response, &response, &response]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-live",
            },
        );
        let api = supervisor(&dir);
        let first = api
            .instance_decision("cid-003-decision-live-1")
            .expect("first decision");
        let second = api
            .instance_decision("cid-003-decision-live-2")
            .expect("second decision");
        assert_eq!(
            first,
            InstanceDecision::AlreadyRunning {
                instance_id: "inst-003-live".to_string()
            }
        );
        assert_eq!(second, first, "repeated decisions are idempotent");
        assert_eq!(loopback.count(), 2);

        // A publication that claims a different owner than the live IPC reply
        // is an identity conflict: fail closed, never attach or start a second.
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-conflict",
            },
        );
        let failure = api
            .instance_decision("cid-003-decision-conflict")
            .expect_err("identity conflict must fail closed");
        assert_eq!(failure.code, "IDENTITY_MISMATCH");
        assert_eq!(failure.correlation_id, "cid-003-decision-conflict");
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_instance_decision_stale_and_stopped_are_never_healthy() {
        let dir = temp_dir("decision-stale");
        let response = status_response("inst-003-stale", std::process::id());
        let mut loopback = Loopback::spawn(&[&response]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: false,
                stopped: false,
                instance_id: "inst-003-stale",
            },
        );
        let api = supervisor(&dir);
        assert_eq!(
            api.instance_decision("cid-003-decision-stale-01")
                .expect("stale decision"),
            InstanceDecision::Stale {
                instance_id: "inst-003-stale".to_string()
            }
        );
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: true,
                instance_id: "inst-003-stale",
            },
        );
        assert_eq!(
            api.instance_decision("cid-003-decision-stopped1")
                .expect("stopped decision"),
            InstanceDecision::Unavailable {
                reason: crash_reason::SHUTDOWN_COMPLETED.to_string()
            }
        );
        assert_eq!(
            loopback.count(),
            0,
            "stale/stopped publications are never probed as healthy"
        );
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_instance_decision_unavailable_when_loopback_is_unreachable() {
        let dir = temp_dir("decision-dead");
        publish(
            &dir,
            PublicationSpec {
                port: 1, // no listener
                fresh: true,
                stopped: false,
                instance_id: "inst-003-dead",
            },
        );
        assert_eq!(
            supervisor(&dir)
                .instance_decision("cid-003-decision-dead-01")
                .expect("unavailable decision"),
            InstanceDecision::Unavailable {
                reason: crash_reason::DAEMON_UNREACHABLE.to_string()
            }
        );
        fs::write(dir.join(RUNTIME_FILE), b"{ not json").expect("corrupt");
        let failure = supervisor(&dir)
            .instance_decision("cid-003-decision-corr-01")
            .expect_err("corrupt publication fails closed");
        assert_eq!(failure.code, "RUNTIME_FILE_CORRUPT");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_read_crash_evidence_distinguishes_all_five_reasons() {
        let dir = temp_dir("evidence");
        let api = supervisor(&dir);

        let none = api
            .read_crash_evidence("cid-003-evidence-none-01")
            .expect("evidence");
        assert_eq!(none.reason, CrashReason::NoRuntimeFile);
        assert!(!none.detected);
        assert_eq!(none.correlation_id, "cid-003-evidence-none-01");
        assert_eq!(none.instance_id, None);

        publish(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: true,
                stopped: true,
                instance_id: "inst-003-ev",
            },
        );
        let stopped = api
            .read_crash_evidence("cid-003-evidence-stopped")
            .expect("evidence");
        assert_eq!(stopped.reason, CrashReason::ShutdownCompleted);
        assert!(!stopped.detected);

        publish(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: false,
                stopped: false,
                instance_id: "inst-003-ev",
            },
        );
        let stale = api
            .read_crash_evidence("cid-003-evidence-stale-1")
            .expect("evidence");
        assert_eq!(stale.reason, CrashReason::HeartbeatStale);
        assert!(stale.detected);
        assert_eq!(stale.instance_id.as_deref(), Some("inst-003-ev"));

        publish(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-ev",
            },
        );
        let unreachable = api
            .read_crash_evidence("cid-003-evidence-unreach")
            .expect("evidence");
        assert_eq!(unreachable.reason, CrashReason::DaemonUnreachable);
        assert!(unreachable.detected);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_identity_mismatch_is_crash_evidence_and_never_a_snapshot() {
        let dir = temp_dir("evidence-mismatch");
        let response = status_response("inst-003-expected", std::process::id());
        let mut loopback = Loopback::spawn(&[&response, &response, &response]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-actual",
            },
        );
        let api = supervisor(&dir);
        let evidence = api
            .read_crash_evidence("cid-003-evidence-mismatch")
            .expect("evidence");
        assert_eq!(evidence.reason, CrashReason::IdentityMismatch);
        assert!(evidence.detected);
        assert_eq!(evidence.instance_id.as_deref(), Some("inst-003-actual"));
        let status = api
            .read_crash_status("cid-003-evidence-mismatch-2")
            .expect("status");
        assert!(status.detected);
        assert_eq!(status.reason, crash_reason::IDENTITY_MISMATCH);
        assert_eq!(status.correlation_id, "cid-003-evidence-mismatch-2");
        let failure = api
            .probe_instance("cid-003-evidence-mismatch-3")
            .expect_err("probe must fail closed");
        assert_eq!(failure.code, "IDENTITY_MISMATCH");
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_healthy_evidence_requires_a_real_loopback_reply() {
        let dir = temp_dir("evidence-ok");
        let response = status_response("inst-003-ok", std::process::id());
        let mut loopback = Loopback::spawn(&[&response]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-ok",
            },
        );
        let evidence = supervisor(&dir)
            .read_crash_evidence("cid-003-evidence-ok-1")
            .expect("evidence");
        assert_eq!(evidence.reason, CrashReason::Ok);
        assert!(evidence.reason.is_healthy());
        assert!(!evidence.detected);
        assert_eq!(evidence.pid, Some(std::process::id()));
        assert_eq!(evidence.heartbeat_seq, Some(9));
        assert_eq!(loopback.count(), 1);
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_invalid_correlation_id_is_rejected_by_every_entry() {
        let dir = temp_dir("bad-cid");
        publish(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-cid",
            },
        );
        let long = "x".repeat(129);
        let api = supervisor(&dir);
        for cid in ["", "short", long.as_str()] {
            let probe = api.probe_instance(cid).expect_err("probe cid");
            assert_eq!(probe.code, "IPC_INVALID_ARGUMENT");
            assert_eq!(probe.correlation_id, cid);
            let crash = api.read_crash_status(cid).expect_err("crash cid");
            assert_eq!(crash.code, "IPC_INVALID_ARGUMENT");
            assert_eq!(crash.correlation_id, cid);
            let shutdown = api
                .graceful_shutdown(cid, ShutdownMode::Graceful)
                .expect_err("shutdown cid");
            assert_eq!(shutdown.code, "IPC_INVALID_ARGUMENT");
            assert_eq!(shutdown.correlation_id, cid);
            let decision = api.instance_decision(cid).expect_err("decision cid");
            assert_eq!(decision.code, "IPC_INVALID_ARGUMENT");
            assert_eq!(decision.correlation_id, cid);
            let evidence = api.read_crash_evidence(cid).expect_err("evidence cid");
            assert_eq!(evidence.code, "IPC_INVALID_ARGUMENT");
            assert_eq!(evidence.correlation_id, cid);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_errors_never_leak_the_publication_token() {
        let dir = temp_dir("redaction");
        let token = "SUPERSECRET-TOKEN-VALUE-003";
        publish_with_token(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-redaction",
            },
            token,
        );
        let api = supervisor(&dir);
        let probe = api
            .probe_instance("cid-003-redaction-0001")
            .expect_err("unreachable probe");
        assert!(!format!("{probe}").contains(token));
        assert!(!probe.reason.contains(token));
        let decision = api
            .instance_decision("cid-003-redaction-0002")
            .expect("unavailable decision");
        assert_eq!(
            decision,
            InstanceDecision::Unavailable {
                reason: crash_reason::DAEMON_UNREACHABLE.to_string()
            }
        );

        fs::write(dir.join(RUNTIME_FILE), b"{ not json").expect("corrupt");
        let crash = api
            .read_crash_evidence("cid-003-redaction-0003")
            .expect_err("corrupt evidence");
        assert!(!format!("{crash}").contains(token));
        let shutdown = api
            .graceful_shutdown("cid-003-redaction-0004", ShutdownMode::Graceful)
            .expect_err("corrupt shutdown");
        assert!(!format!("{shutdown}").contains(token));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_duplicate_shutdown_is_idempotent_without_a_second_exit() {
        let dir = temp_dir("shutdown-idem");
        let response = r#"{"state":"STOPPED","message":"daemon stopped by system.shutdown"}"#;
        let mut loopback = Loopback::spawn(&[response, response]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-shutdown",
            },
        );
        let api = supervisor(&dir);
        let first = api
            .graceful_shutdown("cid-003-shutdown-first-01", ShutdownMode::Graceful)
            .expect("first shutdown");
        assert_eq!(first.state, "STOPPED");
        assert_eq!(first.correlation_id, "cid-003-shutdown-first-01");
        assert_eq!(loopback.count(), 1);

        // The publication is deliberately NOT rewritten as stopped: only the
        // real accepted-shutdown memo can prevent a second exit here.
        let second = api
            .graceful_shutdown("cid-003-shutdown-second1", ShutdownMode::Graceful)
            .expect("duplicate shutdown");
        assert_eq!(second.state, "ALREADY_STOPPED");
        assert_eq!(second.correlation_id, "cid-003-shutdown-second1");
        assert_eq!(
            loopback.count(),
            1,
            "duplicate shutdown must not forward a second exit"
        );

        // A genuinely new instance_id invalidates the memo: it may be stopped.
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-003-shutdown-new",
            },
        );
        let third = api
            .graceful_shutdown(
                "cid-003-shutdown-new-01",
                ShutdownMode::ForceAfterConfirmation,
            )
            .expect("new instance shutdown");
        assert_eq!(third.state, "STOPPED");
        assert_eq!(loopback.count(), 2);
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_real_daemon_process_publication_and_loopback() {
        if std::env::var_os(CHILD_ENV).is_some() {
            run_child_daemon();
            return;
        }
        let dir = temp_dir("realproc");
        let exe = std::env::current_exe().expect("current_exe");
        let mut child = Command::new(exe)
            .arg("--exact")
            .arg(REAL_PROC_TEST)
            .arg("--nocapture")
            .env(CHILD_ENV, "1")
            .env(CHILD_DIR_ENV, &dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn real daemon child process");
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            if let Ok(raw) = fs::read_to_string(dir.join(RUNTIME_FILE)) {
                if raw.contains("\"port\":") && !raw.contains("\"port\":0") {
                    break;
                }
            }
            assert!(Instant::now() < deadline, "real child did not publish");
            thread::sleep(Duration::from_millis(20));
        }
        let api = supervisor(&dir);
        let snapshot = api
            .probe_instance("cid-003-realproc-probe1")
            .expect("real process probe");
        assert_eq!(
            snapshot.pid,
            child.id(),
            "snapshot pid must be the real OS child"
        );
        assert!(snapshot.instance_id.starts_with("inst-realproc-"));
        assert_eq!(snapshot.correlation_id, "cid-003-realproc-probe1");
        assert_eq!(snapshot.daemon_state, "RUNNING");
        let decision = api
            .instance_decision("cid-003-realproc-deci01")
            .expect("real decision");
        assert_eq!(
            decision,
            InstanceDecision::AlreadyRunning {
                instance_id: snapshot.instance_id.clone(),
            }
        );
        let evidence = api
            .read_crash_evidence("cid-003-realproc-eviden")
            .expect("real evidence");
        assert_eq!(evidence.reason, CrashReason::Ok);
        assert!(!evidence.detected);
        assert_eq!(evidence.pid, Some(child.id()));
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc034_instance_lock_release_requires_matching_owner() {
        let dir = temp_dir("lock-034");
        let owner = InstanceLock::acquire(&dir, "inst-034-owner", "cid-034-owner-01")
            .expect("first acquire");
        assert_eq!(owner.instance_id(), "inst-034-owner");
        assert_eq!(owner.pid(), std::process::id());
        assert_eq!(owner.path(), lock_path(&dir));
        let raw = fs::read_to_string(owner.path()).expect("lock file");
        let record = parse_lock(&raw, "cid-034-read-001").expect("parse lock");
        assert_eq!(record.schema, INSTANCE_LOCK_SCHEMA);
        assert!(!raw.contains("token"), "lock file must contain no token");

        let contender =
            InstanceLock::acquire(&dir, "inst-034-other", "cid-034-other-01").expect_err("held");
        assert_eq!(contender.code, "INSTANCE_ALREADY_RUNNING");
        assert_eq!(contender.reason, lock_reason::HELD);

        // A record rewritten to a foreign identity must not be released by
        // this owner: ownership check runs on the held descriptor, and the
        // file is left in place instead of deleting another owner's lock.
        let mut foreign = parse_lock(&raw, "cid-034-foreign-01").expect("parse lock");
        foreign.instance_id = "inst-034-other".to_string();
        fs::write(owner.path(), encode_lock(&foreign)).expect("write foreign record");
        assert_eq!(
            owner
                .release("cid-034-foreign-rele")
                .expect_err("foreign release denied")
                .code,
            "INSTANCE_LOCK_LOST"
        );
        assert!(owner.path().exists());

        // A fresh owner after OS-lock release can reacquire and clean up.
        drop(owner);
        let next = InstanceLock::acquire(&dir, "inst-034-owner", "cid-034-owner-rele")
            .expect("reacquire after OS owner dropped");
        next.release("cid-034-owner-rele2").expect("owner release");
        assert!(!next.path().exists());
        next.release("cid-034-owner-rele3")
            .expect("release is idempotent");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc042_stale_lock_recovery_has_single_winner_and_fails_closed() {
        let dir = temp_dir("lock-042");
        let owner = InstanceLock::acquire(&dir, "inst-042-owner", "cid-042-owner-001")
            .expect("acquire owner");
        publish(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: true,
                stopped: false,
                instance_id: "inst-042-owner",
            },
        );
        // A still-live publication forbids takeover while the OS lock is held.
        let blocked = InstanceLock::acquire(&dir, "inst-042-other", "cid-042-blocked-01")
            .expect_err("live publication blocks recovery");
        assert_eq!(blocked.code, "INSTANCE_ALREADY_RUNNING");
        assert_eq!(blocked.reason, lock_reason::HELD);

        // Simulate a killed owner: the kernel drops the advisory lock without
        // any tombstone or record edit. Cross-source mismatch still fails
        // closed even though the OS lock is now free.
        drop(owner);
        publish(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: true,
                stopped: false,
                instance_id: "inst-042-foreign",
            },
        );
        let mismatch = InstanceLock::acquire(&dir, "inst-042-other", "cid-042-mismatch01")
            .expect_err("cross-source mismatch");
        assert_eq!(mismatch.code, "INSTANCE_LOCK_CORRUPT");
        assert_eq!(mismatch.reason, lock_reason::IDENTITY_MISMATCH);

        // A publication matching the dead owner's lock is adoptable: the free
        // OS lock is proof the old process is gone, even with a fresh-looking
        // heartbeat. No tombstone is involved.
        publish(
            &dir,
            PublicationSpec {
                port: 1,
                fresh: true,
                stopped: false,
                instance_id: "inst-042-owner",
            },
        );
        let recovered = InstanceLock::acquire(&dir, "inst-042-recovered", "cid-042-recover01")
            .expect("recover after owner death");
        assert_eq!(recovered.instance_id(), "inst-042-recovered");
        assert!(
            !fs::read_dir(&dir).expect("read_dir").any(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .contains(".stale-")
            }),
            "no tombstone is needed with an OS-owned lock"
        );
        let loser = InstanceLock::acquire(&dir, "inst-042-loser", "cid-042-loser-001")
            .expect_err("only one OS lock owner");
        assert_eq!(loser.code, "INSTANCE_ALREADY_RUNNING");
        assert_eq!(loser.reason, lock_reason::HELD);

        // A lock overwritten by a foreign identity stops refresh and cannot be
        // removed by the previous owner.
        let mut foreign = parse_lock(
            &fs::read_to_string(recovered.path()).expect("lock"),
            "cid-042-race-01",
        )
        .expect("parse lock");
        foreign.instance_id = "inst-042-loser".to_string();
        fs::write(recovered.path(), encode_lock(&foreign)).expect("write foreign lock");
        assert_eq!(
            recovered
                .refresh("cid-042-refresh01")
                .expect_err("refresh fails closed")
                .code,
            "INSTANCE_LOCK_LOST"
        );
        assert_eq!(
            recovered
                .release("cid-042-release01")
                .expect_err("never delete another owner's lock")
                .code,
            "INSTANCE_LOCK_LOST"
        );
        assert!(recovered.path().exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc003_corrupt_lock_never_starts_or_stales_a_second_daemon() {
        let dir = temp_dir("lock-corrupt");
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(lock_path(&dir), "not json").expect("write corrupt lock");
        assert_eq!(
            InstanceLock::acquire(&dir, "inst-corrupt-01", "cid-corrupt-acquire01")
                .expect_err("corrupt lock fails closed")
                .code,
            "INSTANCE_LOCK_CORRUPT"
        );
        assert_eq!(
            supervisor(&dir)
                .instance_decision("cid-corrupt-decision1")
                .expect_err("corrupt decision fails closed")
                .code,
            "INSTANCE_LOCK_CORRUPT"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // TASK-I1.1-010 / TC-038: additive correlation/causation helper.
    #[test]
    fn tc038_causation_helpers_keep_cid_and_stage_reconciling() {
        let cid = "cid-010-success-00000001";
        let line = format!(
            "[maestro-daemon] command=system.getStatus outcome=ok {} instance_id=inst-010",
            correlation_fields(cid, causation_stage::COMMAND)
        );
        let cause = causation_id(cid, causation_stage::COMMAND).expect("valid cid");
        assert!(cause.starts_with("cause-command-"));
        assert_eq!(cause.len(), "cause-command-".len() + 16);
        assert_eq!(
            cause,
            causation_id(cid, causation_stage::COMMAND).expect("deterministic"),
            "the same UI operation must always produce the same causation token"
        );
        assert_ne!(
            cause,
            causation_id(cid, causation_stage::EVENT).expect("event stage"),
            "command and event stages must not collapse onto one token"
        );
        assert!(line.contains("log_schema=maestro.log/1.6.0"));
        assert!(line.contains(&format!("correlation_id={cid}")));
        assert!(line.contains(&format!("causation_id={cause}")));
        let command_line = format!(
            "correlation_id={cid} {}",
            diagnostic_fields(cid, causation_stage::COMMAND)
        );
        assert_eq!(
            command_line.matches("correlation_id=").count(),
            1,
            "a command line must carry exactly one cid field"
        );
        for stage in causation_stage::ALL {
            assert!(
                causation_id(cid, stage).is_ok(),
                "stage {stage} must be available for Host/Attempt lines"
            );
        }
    }

    #[test]
    fn tc038_causation_failure_rejects_bad_cid_and_unknown_stage() {
        let short = causation_id("cid-1", causation_stage::COMMAND).expect_err("short cid");
        assert_eq!(short.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(short.correlation_id, "cid-1");
        let long = "cid-".to_string() + &"a".repeat(200);
        assert!(causation_id(&long, causation_stage::HOST).is_err());
        let bad_stage = causation_id("cid-010-stage-00000001", "private_reasoning")
            .expect_err("stage allowlist");
        assert_eq!(bad_stage.code, "IPC_INVALID_ARGUMENT");
        assert!(!bad_stage.reason.contains("private_reasoning"));
        assert_eq!(
            causation_id_or_placeholder("cid-1", causation_stage::HOST),
            "cause-host-unavailable"
        );
    }

    #[test]
    fn tc038_causation_boundary_accepts_exact_contract_lengths() {
        let min = "cid-0000"; // exactly 8 bytes
        let max = format!("cid-{}", "0".repeat(124)); // exactly 128 bytes
        assert_eq!(min.len(), 8);
        assert_eq!(max.len(), 128);
        assert!(causation_id(min, causation_stage::ATTEMPT).is_ok());
        assert!(causation_id(&max, causation_stage::HOST).is_ok());
    }

    #[test]
    fn tc038_causation_recovery_after_rejection_reuses_the_same_validation() {
        let bad = causation_id("cid-1", causation_stage::ATTEMPT);
        assert!(bad.is_err());
        let good = "cid-010-recovery-0000001";
        assert!(validate_cid(good).is_ok());
        assert!(causation_id(good, causation_stage::ATTEMPT).is_ok());
        assert_eq!(
            correlation_fields(good, causation_stage::ATTEMPT)
                .matches("correlation_id=")
                .count(),
            1,
            "recovery line must carry exactly one correlation field"
        );
    }

    #[test]
    fn tc038_secret_scan_and_redaction_never_emit_credential_values() {
        let token = "SUPERSECRET-TOKEN-VALUE-010";
        let line = format!(
            "[maestro-daemon] command=db.migrate outcome=error code=DB_MIGRATION_FAILED {} token={token} secret=\"{}\" password: {} private_reasoning=hidden",
            correlation_fields("cid-010-redact-00000001", causation_stage::ATTEMPT),
            token,
            token,
        );
        let sanitized = sanitize_log_line(&line);
        assert!(
            !sanitized.contains(token),
            "negative secret scan must find 0 hits"
        );
        assert!(!sanitized.to_ascii_lowercase().contains("hidden"));
        assert!(sanitized.contains("[REDACTED]"));
        assert!(sanitized.contains("correlation_id=cid-010-redact-00000001"));
        assert!(sanitized.contains("log_schema=maestro.log/1.6.0"));
        assert!(
            !sanitized.contains('\n'),
            "one log record must stay on one line"
        );
        // The frozen redaction test of 003 still holds on the helper path.
        assert!(!sanitize_log_line("reason=token_rejected").contains("[REDACTED]"));
    }

    #[test]
    fn tc038_sanitize_redacts_every_bearer_value() {
        let line =
            "note=bearer FIRST-010 tail=BEARER SECOND-010 last=bearer THIRD-010 reason=token_rejected";
        let sanitized = sanitize_log_line(line);
        assert!(!sanitized.contains("FIRST-010"));
        assert!(!sanitized.contains("SECOND-010"));
        assert!(!sanitized.contains("THIRD-010"));
        assert_eq!(sanitized.matches("[REDACTED]").count(), 3);
        assert!(sanitized.contains("reason=token_rejected"));
    }
}
