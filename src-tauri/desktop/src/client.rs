//! Desktop-side supervisor for the minimal real Daemon.
//!
//! Two hard rules, both from PCR-I1.1-015-003:
//!
//! 1. `RUNNING` is only ever reported after a real TCP round trip succeeded.
//!    A fresh runtime file proves nothing on its own — that is exactly the
//!    stale-healthy state AC-02 forbids.
//! 2. The supervisor never quietly resurrects a daemon it saw die. A daemon
//!    that was killed leaves a stale runtime file, and the state must stay
//!    `DISCONNECTED` until the user asks for a restart. Auto-respawn inside the
//!    1.5 s poll would make the flip unobservable.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use maestro_application::events::OutboxState;
use maestro_daemon::supervisor::{ShutdownMode, ShutdownOutcome, SupervisorApi, SupervisorError};
use maestro_ipc::client as ipc_client;
use maestro_ipc::json::Json as IpcJson;
use serde::Serialize;
use serde_json::{json, Value};

use crate::runtime::{
    is_fresh, now_ms, read_runtime, runtime_path, DaemonRuntime, PROBE_TIMEOUT_MS, RUNTIME_FILE,
};

/// How long the supervisor waits for a freshly spawned daemon to publish its
/// runtime file before calling it `spawn_no_response`.
pub const SPAWN_WAIT_MS: u64 = 5_000;

/// Budget for a `db.*` mutation. Migrations, snapshots and restores run against
/// bundled SQLite and may legitimately exceed the 800 ms health-probe budget;
/// using the probe budget here would report a healthy DB operation as a timeout.
pub const MUTATION_TIMEOUT_MS: u64 = 30_000;

const POLL_STEP: Duration = Duration::from_millis(40);

/// Why a forward of a command failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallFailure {
    /// The daemon answered with a well-formed `ErrorResponse`.
    Rpc(RpcError),
    /// No live daemon publication, or the channel did not answer.
    Unavailable(String),
}

/// Upper bound of the `system.getStatus.outbox` projection (frozen by
/// PCR-I1.1-006-001 constraint 1).
pub const OUTBOX_PROJECTION_LIMIT: usize = 10;

/// The additive `system.getStatus.last_append` projection.
///
/// `outcome` is one of the three tokens `maestro-application` defines
/// (`inserted` / `duplicate` / `skipped`), so a value that is not one of them is
/// withheld instead of being rendered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LastAppend {
    pub event_id: String,
    pub outcome: String,
    pub cursor: u64,
}

impl LastAppend {
    fn parse(value: Option<&Value>) -> Option<Self> {
        let value = value?.as_object()?;
        let event_id = value.get("event_id")?.as_str()?;
        if event_id.is_empty() {
            return None;
        }
        let outcome = value.get("outcome")?.as_str()?;
        if !matches!(outcome, "inserted" | "duplicate" | "skipped") {
            return None;
        }
        Some(Self {
            event_id: event_id.to_string(),
            outcome: outcome.to_string(),
            cursor: value.get("cursor")?.as_u64()?,
        })
    }
}

/// One row of the additive `system.getStatus.outbox` projection: bounded fields
/// only, no payload and no error text.
///
/// `delivered_at` is the one deliberate exception to "never serialise an absent
/// optional field as `null`" (see `EventEnvelopeView`): the frozen client shape
/// of this row declares six always-present fields and
/// `asOutboxEntry` reads it with `readNullableString`, i.e. `string | null`.
/// Emitting `null` here is the contract the frontend pins, not an invention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutboxEntry {
    pub outbox_id: String,
    pub action: String,
    pub state: String,
    pub attempts: u32,
    pub lease_owner_present: bool,
    pub delivered_at: Option<String>,
}

/// Parse the bounded outbox projection. A row with a state the frozen schema does
/// not allow, a negative attempt count or more than ten entries makes the whole
/// projection unavailable rather than partially trusted.
fn parse_outbox(value: Option<&Value>) -> Option<Vec<OutboxEntry>> {
    let rows = value?.as_array()?;
    if rows.len() > OUTBOX_PROJECTION_LIMIT {
        return None;
    }
    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let row = row.as_object()?;
        let state = row.get("state")?.as_str()?;
        OutboxState::parse(state)?;
        entries.push(OutboxEntry {
            outbox_id: row.get("outbox_id")?.as_str()?.to_string(),
            action: row.get("action")?.as_str()?.to_string(),
            state: state.to_string(),
            attempts: u32::try_from(row.get("attempts")?.as_u64()?).ok()?,
            lease_owner_present: row.get("lease_owner_present")?.as_bool()?,
            delivered_at: match row.get("delivered_at")? {
                Value::Null => None,
                Value::String(value) => Some(value.clone()),
                _ => return None,
            },
        });
    }
    Some(entries)
}

/// What one observation concluded. Every identity field is a value the daemon
/// itself reported (over IPC when alive, from its last publication when not) —
/// the desktop never invents one.
///
/// `db_state` is the daemon's real probe when a live round trip succeeded. When
/// no probe can be made (no publication, stale/stopped publication, protocol
/// error, or a result that omits the field) it is the contract's `ERROR`: a DB
/// state that could not be observed is reported as an error, never disguised as
/// a state that sounds valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    pub daemon_state: &'static str,
    pub reason: &'static str,
    pub active_runs: u32,
    pub db_state: String,
    pub scan_state: Option<String>,
    pub instance_id: Option<String>,
    pub pid: Option<u32>,
    pub parent_pid: Option<u32>,
    pub heartbeat_seq: Option<u64>,
    pub heartbeat_at: Option<String>,
    pub started_at: Option<String>,
    pub uptime_ms: Option<u64>,
    /// TASK-I1.1-006 additive diagnostics, straight from the daemon's own
    /// `system.getStatus` reply. `None` means "the daemon did not report it".
    pub event_cursor: Option<u64>,
    pub last_append: Option<LastAppend>,
    pub outbox: Option<Vec<OutboxEntry>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub correlation_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeFailure {
    /// Connection refused / reset — the process is gone.
    Connect(String),
    /// The 800 ms budget expired without a complete answer.
    Timeout,
    /// Bytes came back but they are not a contract envelope.
    Protocol(String),
    /// The daemon answered with a well-formed `ErrorResponse`.
    Rpc(RpcError),
}

impl ProbeFailure {
    pub fn reason(&self) -> &'static str {
        match self {
            ProbeFailure::Connect(_) => "connect_refused",
            ProbeFailure::Timeout => "probe_timeout",
            ProbeFailure::Protocol(_) => "probe_protocol_error",
            ProbeFailure::Rpc(_) => "daemon_error",
        }
    }
}

struct ChildHandle {
    /// Held so the daemon's stdin pipe closes when this process dies; the
    /// daemon treats EOF as "parent is gone" (PCR-003 §1). Never written to,
    /// hence the leading underscore — dropping it is the whole point.
    _stdin: Option<ChildStdin>,
    child: Child,
}

pub struct Supervisor {
    runtime_dir: PathBuf,
    child: Mutex<Option<ChildHandle>>,
    /// Serialises spawn decisions so two concurrent status calls cannot start
    /// two daemons for the same runtime directory.
    spawn_gate: Mutex<()>,
}

impl Supervisor {
    pub fn new(runtime_dir: PathBuf) -> Self {
        Self {
            runtime_dir,
            child: Mutex::new(None),
            spawn_gate: Mutex::new(()),
        }
    }

    /// Runtime directory shared with the supervisor seam.
    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    /// Bring up a daemon **only** when there is no publication to attach to.
    ///
    /// Returns a stable reason token when the daemon could not be brought up.
    /// A stale or stopped publication deliberately does not spawn: that is the
    /// crash-suppression rule AC-02 depends on.
    pub fn ensure_running(&self) -> Option<&'static str> {
        let _gate = self
            .spawn_gate
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        match read_runtime(&self.runtime_dir) {
            Ok(runtime) => {
                if runtime.stopped {
                    return None; // explicitly stopped: wait for a restart request
                }
                if is_fresh(&runtime, now_ms()) {
                    return None; // attach, never spawn a second daemon
                }
                None // stale: the daemon died; do not hide that by respawning
            }
            Err(crate::runtime::RuntimeReadError::NotFound) => self.spawn().err(),
            Err(_) => None, // corrupt publication: reported as such, never guessed
        }
    }

    /// Prepare a cold app launch as an explicit restart request.
    ///
    /// A graceful desktop shutdown leaves a `stopped` publication behind. On
    /// the next launch that publication must be cleared so the existing spawn
    /// path can bring the daemon up and the CLI auto-scan can run. This is the
    /// same decision the user makes by clicking "Start / Reconnect Daemon",
    /// which calls `force_after_confirmation` and clears the publication.
    ///
    /// Returns `true` when a spawn may proceed (no publication, or a stopped
    /// publication that was just cleared). Crash evidence is preserved: a
    /// stale publication, a fresh publication to attach to and a corrupt or
    /// unsupported publication all return `false` without touching the file.
    /// `ensure_running` itself is unchanged and keeps enforcing AC-02.
    pub fn prepare_launch(&self) -> bool {
        let _gate = self
            .spawn_gate
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        match read_runtime(&self.runtime_dir) {
            Ok(runtime) if runtime.stopped => {
                clear_publication(&self.runtime_dir);
                true
            }
            Err(crate::runtime::RuntimeReadError::NotFound) => true,
            Ok(runtime) if !is_fresh(&runtime, now_ms()) => false,
            _ => false,
        }
    }

    /// Start the real daemon and wait (bounded) for its publication.
    pub fn spawn(&self) -> Result<(), &'static str> {
        let mut guard = self
            .child
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(handle) = guard.as_mut() {
            if matches!(handle.child.try_wait(), Ok(None)) {
                return Ok(()); // an earlier child is still alive
            }
        }
        let exe = std::env::current_exe().map_err(|_| "spawn_failed")?;
        let session_id = format!("sess-{}-{:x}", std::process::id(), now_ms());
        let mut command = Command::new(exe);
        command
            .arg("--daemon")
            .arg("--runtime-dir")
            .arg(&self.runtime_dir)
            .arg("--parent-pid")
            .arg(std::process::id().to_string())
            .arg("--session-id")
            .arg(session_id)
            .stdin(Stdio::piped())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: a background daemon must not flash a console.
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.spawn().map_err(|_| "spawn_failed")?;
        let stdin = child.stdin.take();
        *guard = Some(ChildHandle {
            _stdin: stdin,
            child,
        });
        drop(guard);

        // Wait for the publication, not for a fixed sleep.
        let deadline = Instant::now() + Duration::from_millis(SPAWN_WAIT_MS);
        while Instant::now() < deadline {
            match read_runtime(&self.runtime_dir) {
                Ok(runtime) if !runtime.stopped && runtime.port != 0 => return Ok(()),
                _ => std::thread::sleep(POLL_STEP),
            }
        }
        Err("spawn_no_response")
    }

    /// One observation of the daemon, never cached.
    pub fn status(&self, correlation_id: &str) -> Health {
        self.status_with(correlation_id, None)
    }

    /// Same, but a failed start attempt is reported instead of being hidden
    /// behind `no_runtime_file`.
    pub fn status_with(&self, correlation_id: &str, spawn_failure: Option<&'static str>) -> Health {
        let runtime = match read_runtime(&self.runtime_dir) {
            Ok(runtime) => runtime,
            Err(error) => {
                let reason = if error.reason() == "no_runtime_file" {
                    spawn_failure.unwrap_or_else(|| error.reason())
                } else {
                    error.reason()
                };
                return absent(reason);
            }
        };
        if runtime.stopped {
            return from_publication(&runtime, "STOPPED", "shutdown_completed");
        }
        if !is_fresh(&runtime, now_ms()) {
            // The file is older than three missed beats: not evidence of life.
            return from_publication(&runtime, "DISCONNECTED", "heartbeat_stale");
        }
        // Fresh file *and* a real round trip, or it is not RUNNING.
        match self.call(&runtime, correlation_id, "system.getStatus", json!({})) {
            Ok(result) => {
                let mut health = from_ipc(&result);
                health.daemon_state = "RUNNING";
                health.reason = "ok";
                health
            }
            Err(failure) => from_publication(&runtime, "DISCONNECTED", failure.reason()),
        }
    }

    /// Forward `system.shutdown`, keeping the two contractual modes honest.
    ///
    /// * `graceful` stops a live daemon and leaves the `stopped` publication in
    ///   place, so the UI can show STOPPED afterwards.
    /// * `force_after_confirmation` also clears the publication once nothing is
    ///   running any more; that is what makes a later start/reconnect possible
    ///   without inventing a fourth command.
    ///
    /// In both modes a second call is idempotent: it reports `ALREADY_STOPPED`
    /// and never produces a second exit.
    ///
    /// Retained for the 015 regression suite; production shutdown now goes
    /// through `shutdown_via`, which delegates the real call to SupervisorApi.
    #[cfg(test)]
    pub fn shutdown(
        &self,
        correlation_id: &str,
        mode: &str,
        idempotency_key: &str,
    ) -> Result<Value, RpcError> {
        let force = mode == "force_after_confirmation";
        let runtime = match read_runtime(&self.runtime_dir) {
            Ok(runtime) => runtime,
            Err(error) => {
                if force {
                    clear_publication(&self.runtime_dir);
                }
                return Ok(already_stopped(error.reason()));
            }
        };
        if runtime.stopped {
            if force {
                clear_publication(&self.runtime_dir);
            }
            return Ok(already_stopped("shutdown_completed"));
        }
        let params = json!({ "mode": mode, "idempotency_key": idempotency_key });
        match self.call(&runtime, correlation_id, "system.shutdown", params) {
            Ok(result) => {
                if force {
                    clear_publication(&self.runtime_dir);
                }
                Ok(result)
            }
            Err(ProbeFailure::Rpc(error)) => Err(error),
            Err(failure) => {
                // The daemon is not answering: it was killed, or it is gone.
                if force {
                    clear_publication(&self.runtime_dir);
                }
                Ok(already_stopped(failure.reason()))
            }
        }
    }

    /// Shutdown through the frozen 003 seam.
    ///
    /// The supervisor owns the real decision and the JSON-RPC frame; this
    /// client keeps the 015 publication lifecycle in one place. In particular
    /// `force_after_confirmation` clears the publication here (never in the
    /// bridge), so the next getStatus can start a fresh daemon. No second exit
    /// is sent: the supervisor has already stopped the process.
    pub fn shutdown_via(
        &self,
        correlation_id: &str,
        mode: &str,
        idempotency_key: &str,
        api: &dyn SupervisorApi,
    ) -> Result<ShutdownOutcome, SupervisorError> {
        let Some(parsed_mode) = ShutdownMode::from_wire(mode) else {
            return Err(SupervisorError {
                code: "IPC_INVALID_ARGUMENT".to_string(),
                reason: "mode must be graceful or force_after_confirmation".to_string(),
                retryable: false,
                correlation_id: correlation_id.to_string(),
            });
        };
        if idempotency_key.trim().is_empty() {
            return Err(SupervisorError {
                code: "IPC_INVALID_ARGUMENT".to_string(),
                reason: "idempotency_key must not be empty".to_string(),
                retryable: false,
                correlation_id: correlation_id.to_string(),
            });
        }
        let outcome = api.graceful_shutdown(correlation_id, parsed_mode)?;
        if parsed_mode == ShutdownMode::ForceAfterConfirmation {
            clear_publication(&self.runtime_dir);
        }
        Ok(outcome)
    }

    /// One JSON-RPC round trip over the loopback channel, bounded by
    /// `PROBE_TIMEOUT_MS` end to end.
    pub fn call(
        &self,
        runtime: &DaemonRuntime,
        correlation_id: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, ProbeFailure> {
        self.call_with_budget(
            runtime,
            correlation_id,
            method,
            params,
            Duration::from_millis(PROBE_TIMEOUT_MS),
        )
    }

    /// Forward a command only to a daemon that is fresh right now.
    ///
    /// Unlike the observation path this never spawns: a DB mutation is a user
    /// action that must fail with `DAEMON_UNAVAILABLE` when there is no daemon,
    /// rather than starting one behind the operator's back.
    pub fn call_if_running(
        &self,
        correlation_id: &str,
        method: &str,
        params: Value,
        budget: Duration,
    ) -> Result<Value, CallFailure> {
        let runtime = match read_runtime(&self.runtime_dir) {
            Ok(runtime) if runtime.stopped => {
                return Err(CallFailure::Unavailable("shutdown_completed".to_string()))
            }
            Ok(runtime) if is_fresh(&runtime, now_ms()) => runtime,
            Ok(_) => return Err(CallFailure::Unavailable("heartbeat_stale".to_string())),
            Err(error) => return Err(CallFailure::Unavailable(error.reason().to_string())),
        };
        match self.call_with_budget(&runtime, correlation_id, method, params, budget) {
            Ok(result) => Ok(result),
            Err(ProbeFailure::Rpc(error)) => Err(CallFailure::Rpc(error)),
            Err(failure) => Err(CallFailure::Unavailable(failure.reason().to_string())),
        }
    }

    /// Same round trip but with an explicit budget. The 800 ms probe budget is
    /// kept for health observation only; `db.migrate`/`db.backup`/`db.restore`
    /// use [`MUTATION_TIMEOUT_MS`] instead.
    ///
    /// The frame encoding and the response-envelope validation are owned by
    /// `maestro-ipc` (ADR-0020 收敛路径): this method only converts between the
    /// desktop's `serde_json` values and the library's dependency-free `Json`,
    /// then maps the library's failure classification onto [`ProbeFailure`].
    /// There is exactly one protocol implementation in the tree.
    pub fn call_with_budget(
        &self,
        runtime: &DaemonRuntime,
        correlation_id: &str,
        method: &str,
        params: Value,
        budget: Duration,
    ) -> Result<Value, ProbeFailure> {
        let address = SocketAddr::from(([127, 0, 0, 1], runtime.port));
        let request = IpcJson::Object(vec![
            ("jsonrpc".to_string(), IpcJson::Str("2.0".to_string())),
            ("id".to_string(), IpcJson::Str(correlation_id.to_string())),
            ("method".to_string(), IpcJson::Str(method.to_string())),
            ("params".to_string(), value_to_json(&params)),
        ]);
        match ipc_client::call_once(&address, &runtime.token, correlation_id, &request, budget) {
            Ok(result) => Ok(json_to_value(&result)),
            Err(failure) => Err(ProbeFailure::from(failure)),
        }
    }
}

/// Convert a `serde_json` value into the dependency-free `maestro-ipc` `Json`
/// (the desktop side owns this glue: `maestro-ipc` has no `serde` dependency).
pub(crate) fn value_to_json(value: &Value) -> IpcJson {
    match value {
        Value::Null => IpcJson::Null,
        Value::Bool(flag) => IpcJson::Bool(*flag),
        Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                IpcJson::Int(int)
            } else if let Some(uint) = number.as_u64() {
                IpcJson::UInt(uint)
            } else {
                IpcJson::Float(number.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(text) => IpcJson::Str(text.clone()),
        Value::Array(items) => IpcJson::Array(items.iter().map(value_to_json).collect()),
        Value::Object(fields) => IpcJson::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), value_to_json(value)))
                .collect(),
        ),
    }
}

/// The inverse conversion, for results coming back from the daemon.
pub(crate) fn json_to_value(value: &IpcJson) -> Value {
    match value {
        IpcJson::Null => Value::Null,
        IpcJson::Bool(flag) => Value::Bool(*flag),
        IpcJson::Int(int) => Value::from(*int),
        IpcJson::UInt(uint) => Value::from(*uint),
        IpcJson::Float(float) => serde_json::Number::from_f64(*float)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        IpcJson::Str(text) => Value::String(text.clone()),
        IpcJson::Array(items) => Value::Array(items.iter().map(json_to_value).collect()),
        IpcJson::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), json_to_value(value)))
                .collect(),
        ),
    }
}

impl From<ipc_client::Failure> for ProbeFailure {
    fn from(failure: ipc_client::Failure) -> Self {
        match failure {
            ipc_client::Failure::Connect(kind) => ProbeFailure::Connect(kind),
            ipc_client::Failure::Timeout => ProbeFailure::Timeout,
            ipc_client::Failure::Protocol(detail) => ProbeFailure::Protocol(detail),
            ipc_client::Failure::Rpc(error) => ProbeFailure::Rpc(RpcError {
                code: error.code,
                message: error.message,
                retryable: error.retryable,
                correlation_id: error.correlation_id,
            }),
        }
    }
}

#[cfg(test)]
fn already_stopped(reason: &str) -> Value {
    json!({
        "state": "ALREADY_STOPPED",
        "message": format!("daemon is not running ({reason})"),
    })
}

fn clear_publication(dir: &Path) {
    let _ = std::fs::remove_file(runtime_path(dir));
    let _ = std::fs::remove_file(dir.join(format!("{RUNTIME_FILE}.tmp")));
}

/// No publication at all: only the state and the reason are real information,
/// so no identity field is filled in and the DB state is the error sentinel.
fn absent(reason: &'static str) -> Health {
    Health {
        daemon_state: "DISCONNECTED",
        reason,
        active_runs: 0,
        db_state: "ERROR".to_string(),
        scan_state: None,
        instance_id: None,
        pid: None,
        parent_pid: None,
        heartbeat_seq: None,
        heartbeat_at: None,
        started_at: None,
        uptime_ms: None,
        event_cursor: None,
        last_append: None,
        outbox: None,
    }
}

/// Project the daemon's own last publication (it is not answering right now, so
/// the identity and the frozen heartbeat are all we may claim). The last
/// published `db_state` is not trusted as current: without a live probe the
/// honest value is `ERROR`.
fn from_publication(
    runtime: &DaemonRuntime,
    daemon_state: &'static str,
    reason: &'static str,
) -> Health {
    Health {
        daemon_state,
        reason,
        active_runs: 0,
        db_state: "ERROR".to_string(),
        scan_state: None,
        instance_id: Some(runtime.instance_id.clone()),
        pid: Some(runtime.pid),
        parent_pid: Some(runtime.parent_pid),
        heartbeat_seq: Some(runtime.heartbeat_seq),
        heartbeat_at: Some(runtime.heartbeat_at.clone()),
        started_at: Some(runtime.started_at.clone()),
        uptime_ms: None,
        event_cursor: None,
        last_append: None,
        outbox: None,
    }
}

fn from_ipc(result: &Value) -> Health {
    Health {
        daemon_state: "RUNNING",
        reason: "ok",
        active_runs: result
            .get("active_runs")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
        db_state: result
            .get("db_state")
            .and_then(Value::as_str)
            // A result that does not carry the probe state is malformed; report
            // ERROR instead of inventing a plausible-looking state.
            .unwrap_or("ERROR")
            .to_string(),
        scan_state: result
            .get("scan_state")
            .and_then(Value::as_str)
            .map(str::to_owned),
        instance_id: result
            .get("instance_id")
            .and_then(Value::as_str)
            .map(str::to_owned),
        pid: result
            .get("pid")
            .and_then(Value::as_u64)
            .map(|value| value as u32),
        parent_pid: result
            .get("parent_pid")
            .and_then(Value::as_u64)
            .map(|value| value as u32),
        heartbeat_seq: result.get("heartbeat_seq").and_then(Value::as_u64),
        heartbeat_at: result
            .get("heartbeat_at")
            .and_then(Value::as_str)
            .map(str::to_owned),
        started_at: result
            .get("started_at")
            .and_then(Value::as_str)
            .map(str::to_owned),
        uptime_ms: result.get("uptime_ms").and_then(Value::as_u64),
        event_cursor: result.get("event_cursor").and_then(Value::as_u64),
        last_append: LastAppend::parse(result.get("last_append")),
        outbox: parse_outbox(result.get("outbox")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{write_runtime_atomic, HEARTBEAT_STALE_MS, RUNTIME_SCHEMA};

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maestro-015-client-{tag}-{}", now_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn publication(dir: &Path, fresh: bool, stopped: bool) -> DaemonRuntime {
        // Port 1 is never listened on by this test suite: a connect attempt to
        // it is refused, which is exactly the "process is gone" case.
        let runtime = DaemonRuntime {
            schema: RUNTIME_SCHEMA.to_string(),
            instance_id: "inst-dead".to_string(),
            pid: 99_999,
            parent_pid: 1,
            session_id: "sess".to_string(),
            port: 1,
            token: "t0ken".to_string(),
            started_at: "2026-12-08T00:00:00Z".to_string(),
            heartbeat_seq: 12,
            heartbeat_at: "2026-12-08T00:00:12Z".to_string(),
            updated_at_ms: if fresh {
                now_ms()
            } else {
                now_ms().saturating_sub(HEARTBEAT_STALE_MS + 1_000)
            },
            last_idempotency_key: None,
            stopped,
        };
        write_runtime_atomic(dir, &runtime).expect("publish");
        runtime
    }

    #[test]
    fn tc043_no_publication_is_disconnected_without_inventing_fields() {
        let dir = temp_dir("missing");
        let supervisor = Supervisor::new(dir.clone());
        let health = supervisor.status("cid-00000001");
        assert_eq!(health.daemon_state, "DISCONNECTED");
        assert_eq!(health.reason, "no_runtime_file");
        assert_eq!(health.instance_id, None);
        assert_eq!(health.pid, None);
        // No live probe was possible, so the DB state is the frozen `ERROR`
        // sentinel, never a fabricated `NOT_CONFIGURED`.
        assert_eq!(health.db_state, "ERROR");
        // Observation alone never spawns; the file is still absent afterwards.
        assert!(!runtime_path(&dir).exists());
        // A start that cannot produce a publication is reported as such, not
        // silently downgraded to `no_runtime_file`.
        let failed = supervisor.status_with("cid-00000001", Some("spawn_no_response"));
        assert_eq!(failed.reason, "spawn_no_response");
    }

    #[test]
    fn tc043_fresh_file_with_a_dead_socket_is_not_reported_running() {
        // The stale-healthy trap: the file is brand new, the process is gone.
        let dir = temp_dir("stalehealthy");
        publication(&dir, true, false);
        let supervisor = Supervisor::new(dir.clone());
        let health = supervisor.status("cid-00000002");
        assert_eq!(health.daemon_state, "DISCONNECTED");
        assert_ne!(health.reason, "ok");
        assert!(health.reason == "connect_refused" || health.reason == "probe_timeout");
        // The dead pid stays visible so the operator can see what died.
        assert_eq!(health.pid, Some(99_999));
        assert_eq!(health.db_state, "ERROR");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_stale_heartbeat_is_disconnected_before_any_socket_work() {
        let dir = temp_dir("stale");
        publication(&dir, false, false);
        let supervisor = Supervisor::new(dir.clone());
        let health = supervisor.status("cid-00000003");
        assert_eq!(health.daemon_state, "DISCONNECTED");
        assert_eq!(health.reason, "heartbeat_stale");
        assert_eq!(health.db_state, "ERROR");
        // Crash suppression: a stale publication must not be respawned by a poll.
        assert_eq!(supervisor.ensure_running(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_a_stopped_publication_is_stopped_and_never_restarted() {
        let dir = temp_dir("stopped");
        publication(&dir, true, true);
        let supervisor = Supervisor::new(dir.clone());
        let health = supervisor.status("cid-00000004");
        assert_eq!(health.daemon_state, "STOPPED");
        assert_eq!(health.reason, "shutdown_completed");
        assert_eq!(health.db_state, "ERROR");
        assert_eq!(supervisor.ensure_running(), None);
        assert!(runtime_path(&dir).exists(), "STOPPED evidence must survive");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc106_repeat_shutdown_is_idempotent_and_never_signals_a_second_exit() {
        let dir = temp_dir("idem");
        publication(&dir, true, true);
        let supervisor = Supervisor::new(dir.clone());
        let first = supervisor
            .shutdown("cid-00000005", "graceful", "k-1")
            .expect("idempotent shutdown");
        assert_eq!(first["state"], "ALREADY_STOPPED");
        let second = supervisor
            .shutdown("cid-00000006", "graceful", "k-1")
            .expect("still idempotent");
        assert_eq!(second["state"], "ALREADY_STOPPED");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc106_force_shutdown_clears_the_publication_so_a_restart_can_spawn() {
        let dir = temp_dir("force");
        publication(&dir, false, false);
        let supervisor = Supervisor::new(dir.clone());
        let result = supervisor
            .shutdown("cid-00000007", "force_after_confirmation", "k-2")
            .expect("force shutdown");
        assert_eq!(result["state"], "ALREADY_STOPPED");
        assert!(
            !runtime_path(&dir).exists(),
            "force shutdown must clear the stale publication"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc109_corrupt_publication_fails_closed_without_spawning() {
        let dir = temp_dir("corrupt");
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(runtime_path(&dir), b"{ not json").expect("write");
        let supervisor = Supervisor::new(dir.clone());
        let health = supervisor.status("cid-00000008");
        assert_eq!(health.daemon_state, "DISCONNECTED");
        assert_eq!(health.reason, "runtime_file_corrupt");
        assert_eq!(health.db_state, "ERROR");
        assert_eq!(supervisor.ensure_running(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc109_a_status_result_without_a_probe_state_is_reported_as_error() {
        // A malformed result must not be defaulted to a plausible-looking state.
        let health = from_ipc(&json!({ "active_runs": 0 }));
        assert_eq!(health.db_state, "ERROR");
        assert_eq!(health.daemon_state, "RUNNING");
        // A real daemon-reported state is passed through untouched.
        let health = from_ipc(&json!({ "active_runs": 0, "db_state": "READY" }));
        assert_eq!(health.db_state, "READY");
    }

    #[test]
    fn tc043_call_if_running_reports_daemon_unavailable_without_spawning() {
        let dir = temp_dir("unavailable");
        let supervisor = Supervisor::new(dir.clone());
        // No publication at all: a DB command must report DAEMON_UNAVAILABLE and
        // must NOT start a daemon behind the operator's back.
        let missing = supervisor
            .call_if_running(
                "cid-00000009",
                "db.migrate",
                json!({}),
                Duration::from_millis(100),
            )
            .expect_err("no daemon must be unavailable");
        assert_eq!(
            missing,
            CallFailure::Unavailable("no_runtime_file".to_string())
        );
        assert!(
            !runtime_path(&dir).exists(),
            "call_if_running must never spawn"
        );

        // A stopped publication is unavailable with the frozen reason.
        publication(&dir, true, true);
        let stopped = supervisor
            .call_if_running(
                "cid-00000010",
                "db.restore",
                json!({}),
                Duration::from_millis(100),
            )
            .expect_err("stopped daemon must be unavailable");
        assert_eq!(
            stopped,
            CallFailure::Unavailable("shutdown_completed".to_string())
        );

        // A stale heartbeat is unavailable before any socket work.
        publication(&dir, false, false);
        let stale = supervisor
            .call_if_running(
                "cid-00000011",
                "db.backup",
                json!({}),
                Duration::from_millis(100),
            )
            .expect_err("stale daemon must be unavailable");
        assert_eq!(
            stale,
            CallFailure::Unavailable("heartbeat_stale".to_string())
        );

        // A fresh publication with no listener is a connect failure, not a hang.
        publication(&dir, true, false);
        let dead = supervisor
            .call_if_running(
                "cid-00000012",
                "db.migrate",
                json!({}),
                Duration::from_millis(1_000),
            )
            .expect_err("dead socket must be unavailable");
        match dead {
            CallFailure::Unavailable(reason) => {
                assert_eq!(reason, "connect_refused");
            }
            other => panic!("expected Unavailable, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc109_probe_budget_and_stale_threshold_are_the_frozen_values() {
        assert_eq!(PROBE_TIMEOUT_MS, 800);
        assert_eq!(HEARTBEAT_STALE_MS, 3_000);
    }

    #[test]
    fn rqo920_prepare_launch_clears_a_stopped_publication() {
        let dir = temp_dir("launch-stopped");
        publication(&dir, true, true);
        let supervisor = Supervisor::new(dir.clone());
        assert!(supervisor.prepare_launch());
        assert!(
            !runtime_path(&dir).exists(),
            "a cold launch must clear the previous graceful shutdown's Stopped publication"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rqo920_prepare_launch_keeps_a_fresh_publication_for_attach() {
        let dir = temp_dir("launch-fresh");
        publication(&dir, true, false);
        let supervisor = Supervisor::new(dir.clone());
        assert!(!supervisor.prepare_launch());
        assert!(
            runtime_path(&dir).exists(),
            "a fresh publication must be attached to, never cleared"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rqo920_prepare_launch_preserves_stale_crash_evidence() {
        let dir = temp_dir("launch-stale");
        publication(&dir, false, false);
        let supervisor = Supervisor::new(dir.clone());
        assert!(!supervisor.prepare_launch());
        assert!(
            runtime_path(&dir).exists(),
            "AC-02: a stale publication is crash evidence and must survive a launch"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
