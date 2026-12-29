//! Real Tauri v2 desktop shell for Maestro.
//!
//! Only commands declared in contracts/commands.yaml are registered: the three
//! TASK-I1.1-015 system commands, the four additive DB diagnostics commands of
//! TASK-I1.1-016, the read-only `event.replay` (TASK-I1.1-006) and — since
//! TASK-I1.1-013 — the three discovery commands `cli.scan`, `cli.list` and
//! `agentClient.list`. Build identity comes from build.rs (git HEAD, contract
//! file, migrations, build clock); no value is hardcoded in the UI.
//!
//! `system.getStatus` projects the real Daemon: it is a projection of a real
//! JSON-RPC round trip (or a real failure to reach the daemon), never a
//! constant. See `client::Supervisor` for the liveness rules.

pub mod bridge;
// M0 D6: ACP stdio protocol driver (transport-agnostic core + real process
// launcher) and dispatch runtime. The protocol driver is unit-tested with
// in-memory streams; no real CLI is spawned in `cargo test`.
mod acp;
// M2: asset runtime (role / team / workflow libraries) over the frozen
// contract 1.7.0 `role.*` / `team.*` / `workflow.*` commands and existing tables.
mod artifacts;
mod assets;
// S3-I: built-in job adoption runtime (`builtinJob.adopt`, contract 1.9.0)
// over the existing employee / team membership / qualification tables.
mod builtin_jobs;
mod builtin_workflows;
mod client;
mod daemon;
mod db;
mod defects;
mod employees;
// F3 (contract 1.11.0, additive): work item revision binding, draft workflow
// node role assignment, and manual CLI registration.
mod f3_capabilities;
mod tasks;
mod workspaces;
// UPD-001 (docs/48): runtime pack updater (verify / stage / activate / roll back).
mod update;
// TASK-I1.1-013: the discovery runtime (scan orchestration + the four existing
// discovery tables + the three cli.scan.* events). No new command surface lives
// here; the three arms are dispatched in `daemon.rs` and proxied below.
mod discovery;
// M0 D6: one real ACP dispatch + workflow run / execution log reads. All rows
// and events use frozen contract 1.7.0 shapes and already-existing tables.
mod dispatch;
mod runtime;
// M0 D5: work item create/list runtime, dispatched in daemon.rs and proxied
// below. Uses only frozen contract 1.7.0 commands and existing product tables.
mod v2_launch;
mod work_items;

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{command, Manager};

use bridge::DaemonBridge;
use client::{CallFailure, Health, LastAppend, OutboxEntry, Supervisor, MUTATION_TIMEOUT_MS};
use db::{DbBackupResult, DbMigrateResult, DbRestoreResult, DbStatusResult};
use maestro_daemon::supervisor::{
    causation_stage, diagnostic_fields, log_schema, sanitize_log_line,
};

static CORRELATION_SEQUENCE: AtomicU64 = AtomicU64::new(1);

pub(crate) fn correlation_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = CORRELATION_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("cid-{nanos:x}-{sequence:x}")
}

/// One-directional stdout log writer: a closed pipe must never panic the app.
/// TASK-I1.1-010 adds a final redaction pass; the existing one-line format is
/// otherwise unchanged.
pub(crate) fn emit_log(line: &str) {
    let line = sanitize_log_line(line);
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
}

/// Additive diagnostic text sanitiser, shared by log and UI-copy paths.
pub fn redact_diagnostic_text(value: &str) -> String {
    sanitize_log_line(value)
}

pub(crate) fn success_log_line(status: &SystemStatus) -> String {
    format!(
        "[maestro-desktop] command=system.getStatus correlation_id={} daemon_state={} active_runs={} reason={} {}",
        status.correlation_id,
        status.daemon_state,
        status.active_runs,
        status.reason,
        diagnostic_fields(&status.correlation_id, causation_stage::COMMAND)
    )
}

pub(crate) fn probe_error_log_line(correlation_id: &str) -> String {
    format!(
        "[maestro-desktop] command=system.getStatus outcome=error reason=contract_probe_argument correlation_id={correlation_id} {}",
        diagnostic_fields(correlation_id, causation_stage::COMMAND)
    )
}

pub(crate) fn shutdown_log_line(outcome: &str, correlation_id: &str, state: &str) -> String {
    format!(
        "[maestro-desktop] command=system.shutdown outcome={outcome} correlation_id={correlation_id} daemon_state={state} {}",
        diagnostic_fields(correlation_id, causation_stage::COMMAND)
    )
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CommandError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub correlation_id: String,
}

pub(crate) fn contract_probe_error(correlation_id: &str) -> CommandError {
    CommandError {
        code: "IPC_INVALID_ARGUMENT".to_string(),
        message: "unexpected argument diagnostic_probe for system.getStatus".to_string(),
        retryable: true,
        correlation_id: correlation_id.to_string(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildIdentity {
    pub app: &'static str,
    pub version: &'static str,
    pub build_channel: &'static str,
    pub commit: &'static str,
    pub build_id: &'static str,
    pub contract_version: &'static str,
    pub data_source: &'static str,
    pub mock_mode: &'static str,
}

pub(crate) fn build_identity() -> BuildIdentity {
    BuildIdentity {
        app: "maestro-desktop",
        version: env!("CARGO_PKG_VERSION"),
        build_channel: "stable",
        commit: env!("MAESTRO_COMMIT"),
        build_id: env!("MAESTRO_BUILD_ID"),
        contract_version: env!("MAESTRO_CONTRACT_VERSION"),
        data_source: "TAURI_IPC_REAL",
        mock_mode: "DISABLED",
    }
}

#[derive(Debug, Clone, Serialize)]
struct VersionInfo {
    product_version: &'static str,
    contract_version: &'static str,
    db_schema_version: &'static str,
}

fn version_info() -> VersionInfo {
    VersionInfo {
        product_version: env!("CARGO_PKG_VERSION"),
        contract_version: env!("MAESTRO_CONTRACT_VERSION"),
        db_schema_version: env!("MAESTRO_DB_SCHEMA_VERSION"),
    }
}

/// `SystemStatus` plus the daemon's own health fields.
///
/// `contracts/ipc.schema.json#/$defs/SystemStatus` is `additionalProperties:
/// true`, so these extra fields stay inside the frozen contract. Every one of
/// them is copied from the daemon's `system.getStatus` result; the desktop only
/// adds the correlation id and the build identity it owns.
#[derive(Debug, Clone, Serialize)]
pub struct SystemStatus {
    pub daemon_state: &'static str,
    pub db_state: String,
    pub active_runs: u32,
    pub scan_state: String,
    pub reason: &'static str,
    pub correlation_id: String,
    /// Additive 1.6.0 diagnostic metadata; the original cid is still present.
    pub causation_id: String,
    pub log_schema: &'static str,
    pub build: BuildIdentity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heartbeat_seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heartbeat_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uptime_ms: Option<u64>,
    /// TASK-I1.1-006 additive, undeclared, read-only diagnostics. Bounded and
    /// redacted by construction: an integer cursor, the last append outcome and
    /// at most ten outbox rows without any payload or error text. Registered for
    /// in-place formalisation in 1.7.1 (docs/10_IPC_API与事件契约.md); 1.7.0
    /// 本身只加 team.deprecate / workflow.deprecate / task.skip。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_cursor: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_append: Option<LastAppend>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outbox: Option<Vec<OutboxEntry>>,
}

impl SystemStatus {
    pub(crate) fn from_health(health: Health, correlation_id: String) -> Self {
        Self {
            daemon_state: health.daemon_state,
            db_state: health.db_state,
            active_runs: health.active_runs,
            scan_state: health.scan_state.unwrap_or_else(|| "NOT_RUN".to_string()),
            reason: health.reason,
            causation_id: maestro_daemon::supervisor::causation_id_or_placeholder(
                &correlation_id,
                causation_stage::COMMAND,
            ),
            log_schema: log_schema::VERSION,
            correlation_id,
            build: build_identity(),
            instance_id: health.instance_id,
            pid: health.pid,
            parent_pid: health.parent_pid,
            heartbeat_seq: health.heartbeat_seq,
            heartbeat_at: health.heartbeat_at,
            started_at: health.started_at,
            uptime_ms: health.uptime_ms,
            event_cursor: health.event_cursor,
            last_append: health.last_append,
            outbox: health.outbox,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OperationResult {
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The very same id this command wrote to stdout and sent to the daemon
    /// as the JSON-RPC `id`. `OperationResult` allows extra properties in the
    /// contract, so the UI can reconcile three logs without a new command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
}

async fn status_on_blocking_thread(
    bridge: Arc<DaemonBridge>,
    diagnostic_probe: Option<String>,
) -> Result<SystemStatus, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        // Attach/start decisions stay in 015's single spawn_gate implementation
        // on the shared Supervisor; the health decision itself is delegated to
        // SupervisorApi by the bridge.
        let spawn_failure = bridge.supervisor().ensure_running();
        bridge.status(diagnostic_probe, spawn_failure)
    })
    .await
    .map_err(|_| CommandError {
        code: "IPC_ERROR".to_string(),
        message: "status task failed".to_string(),
        retryable: true,
        correlation_id: correlation_id(),
    })?
}

// The wire arguments are deliberately snake_case: the front end,
// contracts/commands.yaml and these commands must agree on one spelling.
// Tauri v2 otherwise camel-cases Rust parameter names, which silently turned
// the out-of-contract probe into a missing `Option` (None) and let the call
// succeed — the client-gate round 20261207T133942Z caught exactly that.
#[command(rename = "system.getStatus", rename_all = "snake_case")]
async fn system_get_status(
    bridge: tauri::State<'_, Arc<DaemonBridge>>,
    diagnostic_probe: Option<String>,
) -> Result<SystemStatus, CommandError> {
    status_on_blocking_thread(Arc::clone(&bridge), diagnostic_probe).await
}

#[command(rename = "system.getVersion")]
fn system_get_version() -> VersionInfo {
    let correlation_id = correlation_id();
    emit_log(&format!(
        "[maestro-desktop] command=system.getVersion correlation_id={correlation_id}"
    ));
    version_info()
}

#[command(rename = "system.shutdown", rename_all = "snake_case")]
async fn system_shutdown(
    bridge: tauri::State<'_, Arc<DaemonBridge>>,
    mode: String,
    idempotency_key: String,
) -> Result<OperationResult, CommandError> {
    let bridge = Arc::clone(&bridge);
    tauri::async_runtime::spawn_blocking(move || bridge.shutdown(&mode, &idempotency_key))
        .await
        .map_err(|_| CommandError {
            code: "IPC_ERROR".to_string(),
            message: "shutdown task failed".to_string(),
            retryable: true,
            correlation_id: correlation_id(),
        })?
}

fn invalid_argument(message: impl Into<String>, correlation_id: &str) -> CommandError {
    CommandError {
        code: "IPC_INVALID_ARGUMENT".to_string(),
        message: message.into(),
        retryable: false,
        correlation_id: correlation_id.to_string(),
    }
}

/// The stable error returned when a `db.*` command finds no live daemon.
///
/// This is a pure mapping so a test can pin the code without starting Tauri.
fn daemon_unavailable_error(reason: &str, correlation_id: &str) -> CommandError {
    CommandError {
        code: "DAEMON_UNAVAILABLE".to_string(),
        message: format!("daemon is not reachable ({reason})"),
        retryable: true,
        correlation_id: correlation_id.to_string(),
    }
}

/// The desensitised stdout line for a `db.*` command with no live daemon.
fn daemon_unavailable_log_line(method: &str, correlation_id: &str) -> String {
    format!(
        "[maestro-desktop] command={method} outcome=error code=DAEMON_UNAVAILABLE correlation_id={correlation_id}"
    )
}

/// The desensitised stdout line for a `db.restore` rejected in the Tauri layer
/// (before it can reach the daemon). A missing/false `confirm` must be auditable
/// exactly like the daemon-layer rejection.
fn restore_confirm_rejection_log_line(correlation_id: &str) -> String {
    format!(
        "[maestro-desktop] command=db.restore outcome=error code=IPC_INVALID_ARGUMENT correlation_id={correlation_id}"
    )
}

fn required_argument(
    value: Option<String>,
    name: &str,
    correlation_id: &str,
) -> Result<String, CommandError> {
    match value {
        Some(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(invalid_argument(
            format!("{name} is required and must not be empty"),
            correlation_id,
        )),
    }
}

/// Forward one `db.*` command to the real daemon, then parse the daemon result
/// into the strict contract type. A result that violates the schema is rejected
/// instead of being handed to the UI as a partially-typed object.
async fn run_db_command(
    supervisor: Arc<Supervisor>,
    method: &'static str,
    params: Value,
    correlation_id: String,
) -> Result<Value, CommandError> {
    let cid = correlation_id.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let budget = std::time::Duration::from_millis(MUTATION_TIMEOUT_MS);
        match supervisor.call_if_running(&correlation_id, method, params, budget) {
            Ok(value) => {
                emit_log(&format!(
                    "[maestro-desktop] command={method} outcome=ok correlation_id={correlation_id}"
                ));
                Ok(value)
            }
            Err(CallFailure::Rpc(error)) => {
                let effective = error.correlation_id.unwrap_or(correlation_id);
                emit_log(&format!(
                    "[maestro-desktop] command={method} outcome=error code={} correlation_id={effective}",
                    error.code
                ));
                Err(CommandError {
                    code: error.code,
                    message: error.message,
                    retryable: error.retryable,
                    correlation_id: effective,
                })
            }
            Err(CallFailure::Unavailable(reason)) => {
                emit_log(&daemon_unavailable_log_line(method, &correlation_id));
                Err(daemon_unavailable_error(&reason, &correlation_id))
            }
        }
    })
    .await
    .map_err(|_| CommandError {
        code: "IPC_ERROR".to_string(),
        message: format!("{method} task failed"),
        retryable: true,
        correlation_id: cid,
    })?
}

fn parse_db_result<T: serde::de::DeserializeOwned>(
    value: Value,
    method: &str,
    correlation_id: &str,
) -> Result<T, CommandError> {
    serde_json::from_value(value).map_err(|error| CommandError {
        code: "IPC_ERROR".to_string(),
        message: format!(
            "{method} returned a result that violates contracts/ipc.schema.json: {error}"
        ),
        retryable: true,
        correlation_id: correlation_id.to_string(),
    })
}

// The DB commands are the four additive methods from contract 1.5.0. They are
// proxies onto the real daemon; this shell never opens a database itself.
#[command(rename = "db.getStatus", rename_all = "snake_case")]
async fn db_get_status(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
) -> Result<DbStatusResult, CommandError> {
    let cid = correlation_id();
    let value = run_db_command(
        Arc::clone(&supervisor),
        "db.getStatus",
        serde_json::json!({}),
        cid.clone(),
    )
    .await?;
    parse_db_result(value, "db.getStatus", &cid)
}

#[command(rename = "db.migrate", rename_all = "snake_case")]
async fn db_migrate(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    idempotency_key: Option<String>,
    failure_injection: Option<String>,
) -> Result<DbMigrateResult, CommandError> {
    let cid = correlation_id();
    let key = required_argument(idempotency_key, "idempotency_key", &cid)?;
    let injection = required_argument(failure_injection, "failure_injection", &cid)?;
    if !matches!(injection.as_str(), "none" | "broken_initial") {
        return Err(invalid_argument(
            "failure_injection must be \"none\" or \"broken_initial\"",
            &cid,
        ));
    }
    let params = serde_json::json!({
        "idempotency_key": key,
        "failure_injection": injection,
    });
    let value = run_db_command(Arc::clone(&supervisor), "db.migrate", params, cid.clone()).await?;
    parse_db_result(value, "db.migrate", &cid)
}

#[command(rename = "db.backup", rename_all = "snake_case")]
async fn db_backup(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    idempotency_key: Option<String>,
) -> Result<DbBackupResult, CommandError> {
    let cid = correlation_id();
    let key = required_argument(idempotency_key, "idempotency_key", &cid)?;
    let params = serde_json::json!({ "idempotency_key": key });
    let value = run_db_command(Arc::clone(&supervisor), "db.backup", params, cid.clone()).await?;
    parse_db_result(value, "db.backup", &cid)
}

#[command(rename = "db.restore", rename_all = "snake_case")]
async fn db_restore(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    idempotency_key: Option<String>,
    backup_id: Option<String>,
    expected_version: Option<String>,
    confirm: Option<bool>,
) -> Result<DbRestoreResult, CommandError> {
    let cid = correlation_id();
    let key = required_argument(idempotency_key, "idempotency_key", &cid)?;
    let backup_id = required_argument(backup_id, "backup_id", &cid)?;
    let expected_version = required_argument(expected_version, "expected_version", &cid)?;
    // Server-side second confirmation: a missing/false `confirm` never reaches
    // the daemon, so a disabled UI button is not the only protection.
    if confirm != Some(true) {
        emit_log(&restore_confirm_rejection_log_line(&cid));
        return Err(invalid_argument(
            "db.restore requires confirm: true; no side effect was performed",
            &cid,
        ));
    }
    let params = serde_json::json!({
        "idempotency_key": key,
        "backup_id": backup_id,
        "expected_version": expected_version,
        "confirm": true,
    });
    let value = run_db_command(Arc::clone(&supervisor), "db.restore", params, cid.clone()).await?;
    parse_db_result(value, "db.restore", &cid)
}

// ---------------------------------------------------------------------------
// event.replay (TASK-I1.1-006)
// ---------------------------------------------------------------------------

/// `contracts/ipc.schema.json#/$defs/EventReplay.limit` bounds.
const EVENT_REPLAY_MIN_LIMIT: i64 = 1;
const EVENT_REPLAY_MAX_LIMIT: i64 = 1_000;

/// `$defs/EventEnvelope`. `deny_unknown_fields` mirrors the schema's
/// `additionalProperties: false`, so a daemon that grew a field is rejected here
/// instead of leaking an undeclared property into the UI.
///
/// Every optional field is both `default` (the daemon may omit it on the wire)
/// **and** `skip_serializing_if = "Option::is_none"`. `default` alone only
/// governs *deserialisation*: without the skip the desktop would serialise an
/// omitted key back to the frontend as `null`, and `src/src/shared/api/ipc.ts`
/// (correctly) rejects a present-but-null `schema_version` /
/// `contract_version` against `contracts/ipc.schema.json`, which types those two
/// as a plain `integer` / `string`. The view must not invent nulls the daemon
/// never sent (G-CLIENT round 20261212T — every replay failed with
/// `IPC_ERROR — schema_version must be an integer >= 1`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EventEnvelopeView {
    pub event_id: String,
    pub cursor: i64,
    pub event_type: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub causation_id: Option<String>,
    pub source: String,
    pub occurred_at: String,
    pub payload: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<i64>,
}

/// `$defs/EventPage`: exactly `events` and `next_cursor`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EventPageView {
    pub events: Vec<EventEnvelopeView>,
    pub next_cursor: i64,
}

/// Validate one page against what `EventEnvelope`/`EventPage` require, beyond
/// what `serde` can express: a positive cursor per row, strictly increasing
/// cursors, an object payload and a bounded next_cursor.
fn validate_event_page(
    page: EventPageView,
    correlation_id: &str,
) -> Result<EventPageView, CommandError> {
    let invalid = |message: String| CommandError {
        code: "IPC_ERROR".to_string(),
        message: format!(
            "event.replay returned a result that violates contracts/ipc.schema.json: {message}"
        ),
        retryable: true,
        correlation_id: correlation_id.to_string(),
    };
    if page.next_cursor < 0 {
        return Err(invalid("next_cursor must be >= 0".to_string()));
    }
    let mut previous = 0i64;
    for event in &page.events {
        if event.cursor < 1 {
            return Err(invalid("cursor must be >= 1".to_string()));
        }
        if event.cursor <= previous {
            return Err(invalid("cursors must be strictly increasing".to_string()));
        }
        previous = event.cursor;
        if event.event_id.trim().is_empty() {
            return Err(invalid("event_id must not be empty".to_string()));
        }
        if !event.payload.is_object() {
            return Err(invalid("payload must be an object".to_string()));
        }
        if event.schema_version.is_some_and(|version| version < 1) {
            return Err(invalid("schema_version must be >= 1".to_string()));
        }
    }
    if !page.events.is_empty() && page.next_cursor < previous {
        return Err(invalid(
            "next_cursor must not be behind the last row".to_string(),
        ));
    }
    Ok(page)
}

/// A stopped or absent daemon may be started by an explicit replay request.
///
/// The observation path (`system.getStatus`) keeps 015's crash-suppression rule
/// unchanged: it never resurrects a daemon it saw die. `event.replay` is not an
/// observation — the operator clicked a button that reads the persisted event
/// log, and the only reader of that log is the daemon, so this one command may
/// start a real `--daemon` process (the same start Start/Reconnect performs).
fn replay_may_start_daemon(reason: &str) -> bool {
    matches!(
        reason,
        "no_runtime_file" | "shutdown_completed" | "heartbeat_stale"
    )
}

fn replay_log_line(outcome: &str, correlation_id: &str, extra: &str) -> String {
    format!(
        "[maestro-desktop] command=event.replay outcome={outcome} correlation_id={correlation_id}{extra}"
    )
}

/// Forward one bounded `event.replay` read, attaching or (for this explicit
/// request only) starting the daemon, within the 800 ms observation budget.
fn run_event_replay(
    supervisor: Arc<Supervisor>,
    params: Value,
    correlation_id: String,
) -> Result<Value, CommandError> {
    let budget = std::time::Duration::from_millis(crate::runtime::PROBE_TIMEOUT_MS);
    match supervisor.call_if_running(&correlation_id, "event.replay", params.clone(), budget) {
        Ok(value) => {
            emit_log(&replay_log_line("ok", &correlation_id, ""));
            Ok(value)
        }
        Err(CallFailure::Rpc(error)) => {
            let effective = error.correlation_id.unwrap_or(correlation_id);
            emit_log(&replay_log_line(
                "error",
                &effective,
                &format!(" code={}", error.code),
            ));
            Err(CommandError {
                code: error.code,
                message: error.message,
                retryable: error.retryable,
                correlation_id: effective,
            })
        }
        Err(CallFailure::Unavailable(reason)) => {
            if !replay_may_start_daemon(&reason) {
                emit_log(&replay_log_line(
                    "error",
                    &correlation_id,
                    &format!(" code=DAEMON_UNAVAILABLE reason={reason}"),
                ));
                return Err(daemon_unavailable_error(&reason, &correlation_id));
            }
            emit_log(&replay_log_line(
                "starting_daemon",
                &correlation_id,
                &format!(" reason={reason}"),
            ));
            if let Err(failure) = supervisor.spawn() {
                emit_log(&replay_log_line(
                    "error",
                    &correlation_id,
                    &format!(" code=DAEMON_UNAVAILABLE reason={failure}"),
                ));
                return Err(daemon_unavailable_error(failure, &correlation_id));
            }
            match supervisor.call_if_running(&correlation_id, "event.replay", params, budget) {
                Ok(value) => {
                    emit_log(&replay_log_line("ok_after_start", &correlation_id, ""));
                    Ok(value)
                }
                Err(CallFailure::Rpc(error)) => {
                    let effective = error.correlation_id.unwrap_or(correlation_id);
                    emit_log(&replay_log_line(
                        "error",
                        &effective,
                        &format!(" code={}", error.code),
                    ));
                    Err(CommandError {
                        code: error.code,
                        message: error.message,
                        retryable: error.retryable,
                        correlation_id: effective,
                    })
                }
                Err(CallFailure::Unavailable(reason)) => {
                    emit_log(&replay_log_line(
                        "error",
                        &correlation_id,
                        &format!(" code=DAEMON_UNAVAILABLE reason={reason}"),
                    ));
                    Err(daemon_unavailable_error(&reason, &correlation_id))
                }
            }
        }
    }
}

#[command(rename = "event.replay", rename_all = "snake_case")]
async fn event_replay(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    after_cursor: Option<i64>,
    limit: Option<i64>,
) -> Result<EventPageView, CommandError> {
    let cid = correlation_id();
    let Some(after_cursor) = after_cursor else {
        return Err(invalid_argument("after_cursor is required", &cid));
    };
    if after_cursor < 0 {
        return Err(invalid_argument("after_cursor must be >= 0", &cid));
    }
    let Some(limit) = limit else {
        return Err(invalid_argument("limit is required", &cid));
    };
    if !(EVENT_REPLAY_MIN_LIMIT..=EVENT_REPLAY_MAX_LIMIT).contains(&limit) {
        return Err(invalid_argument(
            "limit must be 1..=1000 (the server clamps it to 50)",
            &cid,
        ));
    }
    let params = serde_json::json!({ "after_cursor": after_cursor, "limit": limit });
    let supervisor = Arc::clone(&supervisor);
    let cid_for_task = cid.clone();
    let value = tauri::async_runtime::spawn_blocking(move || {
        run_event_replay(supervisor, params, cid_for_task)
    })
    .await
    .map_err(|_| CommandError {
        code: "IPC_ERROR".to_string(),
        message: "event.replay task failed".to_string(),
        retryable: true,
        correlation_id: cid.clone(),
    })??;
    let page: EventPageView = parse_db_result(value, "event.replay", &cid)?;
    validate_event_page(page, &cid)
}

// ---------------------------------------------------------------------------
// cli.scan / cli.list / agentClient.list (TASK-I1.1-013)
// ---------------------------------------------------------------------------

/// `contracts/ipc.schema.json#/$defs/CliScanRequest.include_paths` bound,
/// identical to `maestro_application::discovery::MAX_EXTRA_ROOTS`.
const CLI_SCAN_MAX_INCLUDE_PATHS: usize = 8;

/// Contract bound of `AgentClientListRequest.limit`.
const AGENT_CLIENT_LIST_MIN_LIMIT: i64 = 1;
const AGENT_CLIENT_LIST_MAX_LIMIT: i64 = 500;

/// The `mode` values of `$defs/CliScanRequest`.
fn is_scan_mode(mode: &str) -> bool {
    matches!(mode, "incremental" | "full")
}

/// The `health_state` filter values of `$defs/CliListRequest`.
fn is_cli_health_state(state: &str) -> bool {
    matches!(state, "unknown" | "healthy" | "degraded" | "unhealthy")
}

/// The `resource_kind` filter values of `$defs/AgentClientListRequest`.
fn is_resource_kind(kind: &str) -> bool {
    matches!(
        kind,
        "desktop_app" | "ide_extension" | "local_endpoint" | "developer_tool"
    )
}

/// The `adapter_state` filter values of `$defs/AgentClientListRequest`.
fn is_adapter_state(state: &str) -> bool {
    matches!(
        state,
        "unsupported" | "pending_validation" | "available" | "error"
    )
}

/// Tauri-layer pre-validation of `cli.scan`, mirroring the strict daemon arm.
/// A rejected argument never reaches the daemon, exactly like `db.restore`'s
/// server-side `confirm` check in this file.
fn validate_cli_scan_arguments(
    mode: Option<String>,
    idempotency_key: Option<String>,
    include_paths: Option<Vec<String>>,
) -> Result<(String, String, Vec<String>), CommandError> {
    let cid = &correlation_id();
    let mode = required_argument(mode, "mode", cid)?;
    if !is_scan_mode(&mode) {
        return Err(invalid_argument(
            "mode must be \"incremental\" or \"full\"",
            cid,
        ));
    }
    let key = required_argument(idempotency_key, "idempotency_key", cid)?;
    let paths = match include_paths {
        None => Vec::new(),
        Some(paths) => {
            if paths.len() > CLI_SCAN_MAX_INCLUDE_PATHS {
                return Err(invalid_argument(
                    "include_paths accepts at most 8 roots",
                    cid,
                ));
            }
            if paths.iter().any(|path| path.trim().is_empty()) {
                return Err(invalid_argument(
                    "include_paths must be an array of non-empty strings",
                    cid,
                ));
            }
            paths
        }
    };
    Ok((mode, key, paths))
}

/// Tauri-layer pre-validation of `cli.list`.
fn validate_cli_list_arguments(
    health_state: Option<String>,
    enabled_only: Option<bool>,
) -> Result<(Option<String>, bool), CommandError> {
    let cid = &correlation_id();
    let health_state = match health_state {
        None => None,
        Some(state) => {
            if !is_cli_health_state(&state) {
                return Err(invalid_argument(
                    "health_state is not one of unknown|healthy|degraded|unhealthy",
                    cid,
                ));
            }
            Some(state)
        }
    };
    Ok((health_state, enabled_only.unwrap_or(false)))
}

/// Validated filter bundle for `agentClient.list` (named to keep the public
/// function signature free of clippy::type_complexity).
type AgentClientFilters = (Option<String>, Option<String>, bool, Option<i64>);

/// Tauri-layer pre-validation of `agentClient.list`.
fn validate_agent_client_list_arguments(
    resource_kind: Option<String>,
    adapter_state: Option<String>,
    include_missing: Option<bool>,
    limit: Option<i64>,
) -> Result<AgentClientFilters, CommandError> {
    let cid = &correlation_id();
    let resource_kind = match resource_kind {
        None => None,
        Some(kind) => {
            if !is_resource_kind(&kind) {
                return Err(invalid_argument(
                    "resource_kind is not one of desktop_app|ide_extension|local_endpoint|developer_tool",
                    cid,
                ));
            }
            Some(kind)
        }
    };
    let adapter_state = match adapter_state {
        None => None,
        Some(state) => {
            if !is_adapter_state(&state) {
                return Err(invalid_argument(
                    "adapter_state is not one of unsupported|pending_validation|available|error",
                    cid,
                ));
            }
            Some(state)
        }
    };
    let limit = match limit {
        None => None,
        Some(limit) => {
            if !(AGENT_CLIENT_LIST_MIN_LIMIT..=AGENT_CLIENT_LIST_MAX_LIMIT).contains(&limit) {
                return Err(invalid_argument("limit must be an integer in 1..=500", cid));
            }
            Some(limit)
        }
    };
    Ok((
        resource_kind,
        adapter_state,
        include_missing.unwrap_or(false),
        limit,
    ))
}

/// Forward one discovery command to the real daemon.
///
/// The daemon's `cli.scan` writes into SQLite and may legitimately exceed the
/// 800 ms health-probe budget, so the same 30 s mutation budget as `db.*`
/// applies. The result is returned as the raw JSON value: the frontend's
/// `asCliScanResult` / `asCliListResult` / `asAgentClientListResult` strict
/// parsers (`src/src/shared/api/ipc.ts`) are the single validation point, so
/// no second type projection is maintained here.
async fn run_discovery_command(
    supervisor: Arc<Supervisor>,
    method: &'static str,
    params: Value,
    correlation_id: String,
) -> Result<Value, CommandError> {
    run_db_command(supervisor, method, params, correlation_id).await
}

#[command(rename = "cli.scan", rename_all = "snake_case")]
async fn cli_scan(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    mode: Option<String>,
    idempotency_key: Option<String>,
    include_paths: Option<Vec<String>>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let (mode, key, include_paths) =
        validate_cli_scan_arguments(mode, idempotency_key, include_paths)?;
    let params = serde_json::json!({
        "mode": mode,
        "idempotency_key": key,
        "include_paths": include_paths,
    });
    run_discovery_command(Arc::clone(&supervisor), "cli.scan", params, cid).await
}

#[command(rename = "cli.list", rename_all = "snake_case")]
async fn cli_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    health_state: Option<String>,
    enabled_only: Option<bool>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let (health_state, enabled_only) = validate_cli_list_arguments(health_state, enabled_only)?;
    let mut params = serde_json::Map::new();
    if let Some(state) = health_state {
        params.insert("health_state".to_string(), Value::from(state));
    }
    params.insert("enabled_only".to_string(), Value::from(enabled_only));
    run_discovery_command(
        Arc::clone(&supervisor),
        "cli.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "agentClient.list", rename_all = "snake_case")]
async fn agent_client_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    resource_kind: Option<String>,
    adapter_state: Option<String>,
    include_missing: Option<bool>,
    limit: Option<i64>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let (resource_kind, adapter_state, include_missing, limit) =
        validate_agent_client_list_arguments(resource_kind, adapter_state, include_missing, limit)?;
    let mut params = serde_json::Map::new();
    if let Some(kind) = resource_kind {
        params.insert("resource_kind".to_string(), Value::from(kind));
    }
    if let Some(state) = adapter_state {
        params.insert("adapter_state".to_string(), Value::from(state));
    }
    params.insert("include_missing".to_string(), Value::from(include_missing));
    if let Some(limit) = limit {
        params.insert("limit".to_string(), Value::from(limit));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "agentClient.list",
        Value::Object(params),
        cid,
    )
    .await
}

// M0 D5: the two work item commands declared in contracts/commands.yaml 1.7.0.
// They are additive proxies onto the real daemon, exactly like the discovery
// commands; this shell never opens a database itself.
#[command(rename = "workItem.create", rename_all = "snake_case")]
async fn work_item_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    project_id: Option<String>,
    title: Option<String>,
    description: Option<String>,
    priority: Option<String>,
    repository_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("project_id", project_id),
        ("title", title),
        ("description", description),
        ("priority", priority),
        ("repository_id", repository_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workItem.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workItem.list", rename_all = "snake_case")]
async fn work_item_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    if let Some(cursor) = cursor {
        params.insert("cursor".to_string(), Value::from(cursor));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workItem.list",
        Value::Object(params),
        cid,
    )
    .await
}

// M0 D8: workItem.setStatus (additive, contract 1.7.0) — move one Work Item
// between the three board states (待开始 / 进行中 / 完成). Proxied onto the
// real daemon like the other work item commands.
#[command(rename = "workItem.setStatus", rename_all = "snake_case")]
async fn work_item_set_status(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    status: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id),
        ("status", status),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workItem.setStatus",
        Value::Object(params),
        cid,
    )
    .await
}

// M0 D6: `execution.dispatchPrompt` (additive, contract 1.7.0) plus the two
// already-declared read commands `workflowRun.list` / `executionLog.list`.
// Additive proxies onto the real daemon; the shell never spawns a CLI itself.
// M2 D1: role library commands (additive, contract 1.7.0). Each proxies onto
// the real daemon like the work item commands; the asset runtime owns strict
// params, idempotency, events and rows.
#[command(rename = "role.create", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn role_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    name: Option<String>,
    responsibility: Option<String>,
    description: Option<String>,
    skills: Option<Vec<String>>,
    input_schema: Option<Value>,
    output_schema: Option<Value>,
    acceptance_rules: Option<Vec<Value>>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("name", name.map(Value::from)),
        ("responsibility", responsibility.map(Value::from)),
        ("description", description.map(Value::from)),
        (
            "skills",
            skills.map(|v| Value::Array(v.into_iter().map(Value::from).collect())),
        ),
        ("input_schema", input_schema),
        ("output_schema", output_schema),
        ("acceptance_rules", acceptance_rules.map(Value::Array)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "role.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "role.list", rename_all = "snake_case")]
async fn role_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    if let Some(value) = cursor {
        params.insert("cursor".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "role.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "role.get", rename_all = "snake_case")]
async fn role_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "role.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "role.publish", rename_all = "snake_case")]
async fn role_publish(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    asset_id: Option<String>,
    draft_version_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("asset_id", asset_id),
        ("draft_version_id", draft_version_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "role.publish",
        Value::Object(params),
        cid,
    )
    .await
}

// I2-T01: activate the already-declared `role.updateDraft` command. The Tauri
// layer only proxies; the daemon enforces read-only built-ins, optimistic
// concurrency, published-version isolation and idempotency.
#[command(rename = "role.updateDraft", rename_all = "snake_case")]
async fn role_update_draft(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    role_id: Option<String>,
    expected_version: Option<i64>,
    draft: Option<Value>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("role_id", role_id.map(Value::from)),
        ("expected_version", expected_version.map(Value::from)),
        ("draft", draft),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "role.updateDraft",
        Value::Object(params),
        cid,
    )
    .await
}

// M2 D2: team + employee library commands (additive, contract 1.7.0). Team
// reuses the shared asset runtime; employees use the employee runtime.
#[command(rename = "team.create", rename_all = "snake_case")]
async fn team_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    name: Option<String>,
    description: Option<String>,
    members: Option<Vec<Value>>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("name", name.map(Value::from)),
        ("description", description.map(Value::from)),
        ("members", members.map(Value::Array)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "team.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "team.list", rename_all = "snake_case")]
async fn team_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    if let Some(value) = cursor {
        params.insert("cursor".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "team.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "team.get", rename_all = "snake_case")]
async fn team_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "team.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "team.publish", rename_all = "snake_case")]
async fn team_publish(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    asset_id: Option<String>,
    draft_version_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("asset_id", asset_id),
        ("draft_version_id", draft_version_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "team.publish",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "employee.create", rename_all = "snake_case")]
async fn employee_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    display_name: Option<String>,
    description: Option<String>,
    skill_tags: Option<Vec<String>>,
    role_ids: Option<Vec<String>>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("display_name", display_name.map(Value::from)),
        ("description", description.map(Value::from)),
        (
            "skill_tags",
            skill_tags.map(|v| Value::Array(v.into_iter().map(Value::from).collect())),
        ),
        (
            "role_ids",
            role_ids.map(|v| Value::Array(v.into_iter().map(Value::from).collect())),
        ),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "employee.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "employee.list", rename_all = "snake_case")]
async fn employee_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    if let Some(value) = cursor {
        params.insert("cursor".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "employee.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "employee.get", rename_all = "snake_case")]
async fn employee_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "employee.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "employee.disable", rename_all = "snake_case")]
async fn employee_disable(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [("id", id), ("idempotency_key", idempotency_key)] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "employee.disable",
        Value::Object(params),
        cid,
    )
    .await
}

// M2 D3: workflow library commands (additive, contract 1.7.0). Reuse the
// shared asset runtime for create/list/get/publish plus read-only validate.
#[command(rename = "workflow.create", rename_all = "snake_case")]
async fn workflow_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    name: Option<String>,
    description: Option<String>,
    nodes: Option<Vec<Value>>,
    edges: Option<Vec<Value>>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("name", name.map(Value::from)),
        ("description", description.map(Value::from)),
        ("nodes", nodes.map(Value::Array)),
        ("edges", edges.map(Value::Array)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflow.list", rename_all = "snake_case")]
async fn workflow_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    if let Some(value) = cursor {
        params.insert("cursor".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflow.get", rename_all = "snake_case")]
async fn workflow_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflow.publish", rename_all = "snake_case")]
async fn workflow_publish(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    asset_id: Option<String>,
    draft_version_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("asset_id", asset_id),
        ("draft_version_id", draft_version_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.publish",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflow.validate", rename_all = "snake_case")]
async fn workflow_validate(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.validate",
        Value::Object(params),
        cid,
    )
    .await
}

// S2-I (contract 1.12.0, additive): workflow draft editing / deprecation and
// the built-in workflow catalog + adoption. The Tauri layer only proxies; the
// daemon enforces read-only built-ins and idempotency.
#[command(rename = "workflow.updateDraft", rename_all = "snake_case")]
async fn workflow_update_draft(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    workflow_id: Option<String>,
    expected_version: Option<i64>,
    draft: Option<Value>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("workflow_id", workflow_id.map(Value::from)),
        ("expected_version", expected_version.map(Value::from)),
        ("draft", draft),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.updateDraft",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflow.deprecate", rename_all = "snake_case")]
async fn workflow_deprecate(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    asset_id: Option<String>,
    version_id: Option<String>,
    reason: Option<String>,
    expected_version: Option<i64>,
    superseded_by_version_id: Option<Value>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("asset_id", asset_id.map(Value::from)),
        ("version_id", version_id.map(Value::from)),
        ("reason", reason.map(Value::from)),
        ("expected_version", expected_version.map(Value::from)),
        ("superseded_by_version_id", superseded_by_version_id),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.deprecate",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "builtinWorkflow.list", rename_all = "snake_case")]
async fn builtin_workflow_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    if let Some(value) = cursor {
        params.insert("cursor".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "builtinWorkflow.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "builtinWorkflow.adopt", rename_all = "snake_case")]
async fn builtin_workflow_adopt(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    builtin_key: Option<String>,
    name: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("builtin_key", builtin_key),
        ("name", name),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "builtinWorkflow.adopt",
        Value::Object(params),
        cid,
    )
    .await
}

// M2 D4: development iteration + task claim runtime commands (additive,
// contract 1.7.0). Register only commands already declared in the contract.
#[command(rename = "iteration.create", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn iteration_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    work_item_revision_id: Option<String>,
    name: Option<String>,
    goal: Option<String>,
    exit_criteria: Option<Vec<String>>,
    scope: Option<Vec<String>>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id.map(Value::from)),
        (
            "work_item_revision_id",
            work_item_revision_id.map(Value::from),
        ),
        ("name", name.map(Value::from)),
        ("goal", goal.map(Value::from)),
        ("exit_criteria", exit_criteria.map(|v| serde_json::json!(v))),
        ("scope", scope.map(|v| serde_json::json!(v))),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "iteration.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "iteration.list", rename_all = "snake_case")]
async fn iteration_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "iteration.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "iteration.get", rename_all = "snake_case")]
async fn iteration_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "iteration.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "iteration.transition", rename_all = "snake_case")]
async fn iteration_transition(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
    target_state: Option<String>,
    expected_version: Option<i64>,
    reason: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("id", id.map(Value::from)),
        ("target_state", target_state.map(Value::from)),
        ("reason", reason.map(Value::from)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    if let Some(version) = expected_version {
        params.insert("expected_version".to_string(), Value::from(version));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "iteration.transition",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "developmentTask.createBatch", rename_all = "snake_case")]
async fn development_task_create_batch(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    iteration_id: Option<String>,
    tasks: Option<Vec<Value>>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id.map(Value::from)),
        ("iteration_id", iteration_id.map(Value::from)),
        ("tasks", tasks.map(Value::Array)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "developmentTask.createBatch",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "developmentTask.list", rename_all = "snake_case")]
async fn development_task_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    iteration_id: Option<String>,
    state: Option<String>,
    assignee_id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id),
        ("iteration_id", iteration_id),
        ("state", state),
        ("assignee_id", assignee_id),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "developmentTask.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "developmentTask.get", rename_all = "snake_case")]
async fn development_task_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "developmentTask.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "developmentTask.claim", rename_all = "snake_case")]
async fn development_task_claim(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    development_task_id: Option<String>,
    employee_id: Option<String>,
    team_member_id: Option<String>,
    ttl_seconds: Option<i64>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("development_task_id", development_task_id.map(Value::from)),
        ("employee_id", employee_id.map(Value::from)),
        ("team_member_id", team_member_id.map(Value::from)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    if let Some(ttl) = ttl_seconds {
        params.insert("ttl_seconds".to_string(), Value::from(ttl));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "developmentTask.claim",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "developmentTask.transition", rename_all = "snake_case")]
async fn development_task_transition(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
    target_state: Option<String>,
    expected_version: Option<i64>,
    reason: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("id", id.map(Value::from)),
        ("target_state", target_state.map(Value::from)),
        ("reason", reason.map(Value::from)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    if let Some(version) = expected_version {
        params.insert("expected_version".to_string(), Value::from(version));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "developmentTask.transition",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "developmentTask.releaseClaim", rename_all = "snake_case")]
async fn development_task_release_claim(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("id", id.map(Value::from)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "developmentTask.releaseClaim",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "repository.add", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn repository_add(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    project_id: Option<String>,
    name: Option<String>,
    canonical_root: Option<String>,
    remote_url: Option<String>,
    default_branch: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("project_id", project_id),
        ("name", name),
        ("canonical_root", canonical_root),
        ("remote_url", remote_url),
        ("default_branch", default_branch),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "repository.add",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "repository.list", rename_all = "snake_case")]
async fn repository_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
    project_id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("cursor", cursor.map(Value::from)),
        ("project_id", project_id.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "repository.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "repository.get", rename_all = "snake_case")]
async fn repository_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "repository.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workspace.create", rename_all = "snake_case")]
async fn workspace_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    node_task_id: Option<String>,
    repository_id: Option<String>,
    base_commit: Option<String>,
    workspace_type: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("node_task_id", node_task_id),
        ("repository_id", repository_id),
        ("base_commit", base_commit),
        ("workspace_type", workspace_type),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workspace.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workspace.list", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn workspace_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
    project_id: Option<String>,
    work_item_id: Option<String>,
    workflow_run_id: Option<String>,
    node_task_id: Option<String>,
    employee_id: Option<String>,
    state: Option<String>,
    scope_type: Option<String>,
    from_utc: Option<String>,
    to_utc: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("cursor", cursor),
        ("project_id", project_id),
        ("work_item_id", work_item_id),
        ("workflow_run_id", workflow_run_id),
        ("node_task_id", node_task_id),
        ("employee_id", employee_id),
        ("state", state),
        ("scope_type", scope_type),
        ("from_utc", from_utc),
        ("to_utc", to_utc),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workspace.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workspace.get", rename_all = "snake_case")]
async fn workspace_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workspace.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workspace.capture", rename_all = "snake_case")]
async fn workspace_capture(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    workspace_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("workspace_id", workspace_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workspace.capture",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workspace.remove", rename_all = "snake_case")]
async fn workspace_remove(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    workspace_id: Option<String>,
    confirm_no_active_attempt: Option<bool>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("workspace_id", workspace_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(confirm) = confirm_no_active_attempt {
        params.insert(
            "confirm_no_active_attempt".to_string(),
            Value::from(confirm),
        );
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workspace.remove",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "artifact.register", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn artifact_register(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    project_id: Option<String>,
    artifact_type: Option<String>,
    name: Option<String>,
    uri: Option<String>,
    relative_path: Option<String>,
    content_hash: Option<String>,
    size_bytes: Option<i64>,
    media_type: Option<String>,
    metadata: Option<Value>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("project_id", project_id),
        ("artifact_type", artifact_type),
        ("name", name),
        ("uri", uri),
        ("relative_path", relative_path),
        ("content_hash", content_hash),
        ("media_type", media_type),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(size) = size_bytes {
        params.insert("size_bytes".to_string(), Value::from(size));
    }
    if let Some(metadata) = metadata {
        params.insert("metadata".to_string(), metadata);
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "artifact.register",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "artifact.list", rename_all = "snake_case")]
async fn artifact_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    node_task_id: Option<String>,
    artifact_type: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id),
        ("node_task_id", node_task_id),
        ("artifact_type", artifact_type),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "artifact.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "artifact.get", rename_all = "snake_case")]
async fn artifact_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "artifact.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "artifact.open", rename_all = "snake_case")]
async fn artifact_open(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    artifact_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("artifact_id", artifact_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "artifact.open",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "handoff.list", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn handoff_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
    project_id: Option<String>,
    work_item_id: Option<String>,
    workflow_run_id: Option<String>,
    node_task_id: Option<String>,
    employee_id: Option<String>,
    state: Option<String>,
    scope_type: Option<String>,
    from_utc: Option<String>,
    to_utc: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("cursor", cursor),
        ("project_id", project_id),
        ("work_item_id", work_item_id),
        ("workflow_run_id", workflow_run_id),
        ("node_task_id", node_task_id),
        ("employee_id", employee_id),
        ("state", state),
        ("scope_type", scope_type),
        ("from_utc", from_utc),
        ("to_utc", to_utc),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "handoff.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "handoff.get", rename_all = "snake_case")]
async fn handoff_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "handoff.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "handoff.accept", rename_all = "snake_case")]
async fn handoff_accept(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    handoff_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("handoff_id", handoff_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "handoff.accept",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "handoff.consume", rename_all = "snake_case")]
async fn handoff_consume(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    handoff_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("handoff_id", handoff_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "handoff.consume",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "defect.create", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn defect_create(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    qa_node_task_id: Option<String>,
    qa_attempt_id: Option<String>,
    target_development_task_id: Option<String>,
    title: Option<String>,
    description: Option<String>,
    severity: Option<String>,
    test_commit_hash: Option<String>,
    reproduction_steps: Option<Value>,
    evidence_artifact_ids: Option<Value>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("qa_node_task_id", qa_node_task_id),
        ("qa_attempt_id", qa_attempt_id),
        ("target_development_task_id", target_development_task_id),
        ("title", title),
        ("description", description),
        ("severity", severity),
        ("test_commit_hash", test_commit_hash),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(steps) = reproduction_steps {
        params.insert("reproduction_steps".to_string(), steps);
    }
    if let Some(evidence) = evidence_artifact_ids {
        params.insert("evidence_artifact_ids".to_string(), evidence);
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "defect.create",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "defect.get", rename_all = "snake_case")]
async fn defect_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "defect.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "defect.list", rename_all = "snake_case")]
async fn defect_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    status: Option<String>,
    severity: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id),
        ("status", status),
        ("severity", severity),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "defect.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "defect.triage", rename_all = "snake_case")]
async fn defect_triage(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    defect_id: Option<String>,
    target_development_task_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("defect_id", defect_id),
        ("target_development_task_id", target_development_task_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "defect.triage",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "rework.createCycle", rename_all = "snake_case")]
async fn rework_create_cycle(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    defect_id: Option<String>,
    development_task_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("defect_id", defect_id),
        ("development_task_id", development_task_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "rework.createCycle",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "rework.get", rename_all = "snake_case")]
async fn rework_get(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(value) = id {
        params.insert("id".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "rework.get",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "rework.list", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn rework_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
    project_id: Option<String>,
    work_item_id: Option<String>,
    workflow_run_id: Option<String>,
    node_task_id: Option<String>,
    employee_id: Option<String>,
    state: Option<String>,
    scope_type: Option<String>,
    from_utc: Option<String>,
    to_utc: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("cursor", cursor),
        ("project_id", project_id),
        ("work_item_id", work_item_id),
        ("workflow_run_id", workflow_run_id),
        ("node_task_id", node_task_id),
        ("employee_id", employee_id),
        ("state", state),
        ("scope_type", scope_type),
        ("from_utc", from_utc),
        ("to_utc", to_utc),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "rework.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "rework.transition", rename_all = "snake_case")]
async fn rework_transition(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    rework_cycle_id: Option<String>,
    target_state: Option<String>,
    expected_version: Option<i64>,
    resolution_note: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("rework_cycle_id", rework_cycle_id),
        ("target_state", target_state),
        ("resolution_note", resolution_note),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(version) = expected_version {
        params.insert("expected_version".to_string(), Value::from(version));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "rework.transition",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "execution.createPlan", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn execution_create_plan(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    work_item_revision_id: Option<String>,
    workflow_version_id: Option<String>,
    team_version_id: Option<String>,
    executor_mappings: Option<Value>,
    idempotency_key: Option<String>,
    raw_input: Option<String>,
    title: Option<String>,
    acceptance: Option<Value>,
    flow_key: Option<String>,
    confidence: Option<String>,
    crew_mapping: Option<Value>,
    tool_reasons: Option<Value>,
    draft_json: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id.map(Value::from)),
        (
            "work_item_revision_id",
            work_item_revision_id.map(Value::from),
        ),
        ("workflow_version_id", workflow_version_id.map(Value::from)),
        ("team_version_id", team_version_id.map(Value::from)),
        ("executor_mappings", executor_mappings),
        ("idempotency_key", idempotency_key.map(Value::from)),
        ("raw_input", raw_input.map(Value::from)),
        ("title", title.map(Value::from)),
        ("acceptance", acceptance),
        ("flow_key", flow_key.map(Value::from)),
        ("confidence", confidence.map(Value::from)),
        ("crew_mapping", crew_mapping),
        ("tool_reasons", tool_reasons),
        ("draft_json", draft_json.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "execution.createPlan",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "execution.validatePlan", rename_all = "snake_case")]
async fn execution_validate_plan(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(id) = id {
        params.insert("id".to_string(), Value::from(id));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "execution.validatePlan",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "execution.createRun", rename_all = "snake_case")]
async fn execution_create_run(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    plan_id: Option<String>,
    expected_revision: Option<i64>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("plan_id", plan_id.map(Value::from)),
        ("expected_revision", expected_revision.map(Value::from)),
        ("idempotency_key", idempotency_key.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "execution.createRun",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflowRun.cancel", rename_all = "snake_case")]
async fn workflow_run_cancel(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    workflow_run_id: Option<String>,
    reason: Option<String>,
    idempotency_key: Option<String>,
    elapsed_ms: Option<i64>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("workflow_run_id", workflow_run_id.map(Value::from)),
        ("reason", reason.map(Value::from)),
        ("idempotency_key", idempotency_key.map(Value::from)),
        ("elapsed_ms", elapsed_ms.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflowRun.cancel",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "execution.dispatchPrompt", rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn execution_dispatch_prompt(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    cli_id: Option<String>,
    cli_path: Option<String>,
    prompt: Option<String>,
    cwd: Option<String>,
    timeout_ms: Option<i64>,
    idempotency_key: Option<String>,
    mode: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id),
        ("cli_id", cli_id),
        ("cli_path", cli_path),
        ("prompt", prompt),
        ("cwd", cwd),
        ("idempotency_key", idempotency_key),
        ("mode", mode),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    if let Some(timeout) = timeout_ms {
        params.insert("timeout_ms".to_string(), Value::from(timeout));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "execution.dispatchPrompt",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflowRun.list", rename_all = "snake_case")]
async fn workflow_run_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
    work_item_id: Option<String>,
    workflow_run_id: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("page_size", page_size.map(Value::from)),
        ("cursor", cursor.map(Value::from)),
        ("work_item_id", work_item_id.map(Value::from)),
        ("workflow_run_id", workflow_run_id.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflowRun.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "executionLog.list", rename_all = "snake_case")]
async fn execution_log_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    stream_id: Option<String>,
    after_seq: Option<i64>,
    limit: Option<i64>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("stream_id", stream_id.map(Value::from)),
        ("after_seq", after_seq.map(Value::from)),
        ("limit", limit.map(Value::from)),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), value);
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "executionLog.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "builtinJob.adopt", rename_all = "snake_case")]
async fn builtin_job_adopt(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    job_key: Option<String>,
    role_version_id: Option<String>,
    team_version_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("job_key", job_key),
        ("role_version_id", role_version_id),
        ("team_version_id", team_version_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "builtinJob.adopt",
        Value::Object(params),
        cid,
    )
    .await
}

// S4-I (contract 1.10.0, additive): the built-in job catalog read and the
// draft-team member removal ride on the same daemon proxy; no DB is opened in
// the shell.
#[command(rename = "builtinJob.list", rename_all = "snake_case")]
async fn builtin_job_list(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    page_size: Option<i64>,
    cursor: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    if let Some(size) = page_size {
        params.insert("page_size".to_string(), Value::from(size));
    }
    if let Some(value) = cursor {
        params.insert("cursor".to_string(), Value::from(value));
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "builtinJob.list",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "team.removeMember", rename_all = "snake_case")]
async fn team_remove_member(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    team_version_id: Option<String>,
    team_member_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("team_version_id", team_version_id),
        ("team_member_id", team_member_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "team.removeMember",
        Value::Object(params),
        cid,
    )
    .await
}

// F3 additive commands (contract 1.11.0): bind a work item revision to
// published workflow/team versions, set a draft workflow node's required
// role version, and register a manual local CLI installation.
#[command(rename = "workItem.bindRevisions", rename_all = "snake_case")]
async fn work_item_bind_revisions(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    work_item_id: Option<String>,
    workflow_version_id: Option<String>,
    team_version_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("work_item_id", work_item_id),
        ("workflow_version_id", workflow_version_id),
        ("team_version_id", team_version_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workItem.bindRevisions",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "workflow.setNodeRole", rename_all = "snake_case")]
async fn workflow_set_node_role(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    workflow_version_id: Option<String>,
    node_key: Option<String>,
    required_role_version_id: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("workflow_version_id", workflow_version_id),
        ("node_key", node_key),
        ("required_role_version_id", required_role_version_id),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "workflow.setNodeRole",
        Value::Object(params),
        cid,
    )
    .await
}

#[command(rename = "cli.register", rename_all = "snake_case")]
async fn cli_register(
    supervisor: tauri::State<'_, Arc<Supervisor>>,
    cli_kind: Option<String>,
    display_name: Option<String>,
    executable_path: Option<String>,
    idempotency_key: Option<String>,
) -> Result<Value, CommandError> {
    let cid = correlation_id();
    let mut params = serde_json::Map::new();
    for (key, value) in [
        ("cli_kind", cli_kind),
        ("display_name", display_name),
        ("executable_path", executable_path),
        ("idempotency_key", idempotency_key),
    ] {
        if let Some(value) = value {
            params.insert(key.to_string(), Value::from(value));
        }
    }
    run_discovery_command(
        Arc::clone(&supervisor),
        "cli.register",
        Value::Object(params),
        cid,
    )
    .await
}

/// Runtime directory for the daemon publication.
///
/// Windows: `%LOCALAPPDATA%\local.maestro.desktop\runtime\`. No extra ACL work
/// is done: the file lives in the per-user local app data directory.
fn runtime_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let base = app.path().app_local_data_dir()?;
    Ok(base.join("runtime"))
}

/// Process-wide updater handle: the protocol handler and the boot guard must see
/// exactly one engine, or two writers could disagree about `active.json`.
#[derive(Clone)]
struct UpdateState(std::sync::Arc<std::sync::Mutex<update::Engine>>);

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// Serve one file out of an activated runtime pack. Returns `None` when the
/// pack does not contain it, so the caller can fall back to the built-in assets.
fn serve_from_pack(root: &std::path::Path, relative: &str) -> Option<Vec<u8>> {
    let mut candidate = root.join(relative);
    // Client-side routes have no extension: fall back to the pack's index.html.
    if !candidate.is_file() && !relative.contains('.') {
        candidate = root.join("index.html");
    }
    let canonical_root = root.canonicalize().ok()?;
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(&canonical_root) {
        return None;
    }
    std::fs::read(canonical).ok()
}

pub fn run() {
    // The same binary is the daemon: `--daemon` never boots a window.
    if let Some(code) = daemon::maybe_run_from_args() {
        std::process::exit(code);
    }
    // The same binary also verifies/activates packs from a terminal, which is
    // how the update chain is tested without driving the GUI.
    if let Some(code) = update::maybe_run_from_args() {
        std::process::exit(code);
    }
    tauri::Builder::default()
        .register_uri_scheme_protocol("maestro", |ctx, request| {
            let app = ctx.app_handle();
            let state = app.state::<UpdateState>();
            let raw_path = request.uri().path().trim_start_matches('/').to_string();
            let path = if raw_path.is_empty() {
                "index.html".to_string()
            } else {
                raw_path
            };
            let pack_root = {
                let engine = match state.0.lock() {
                    Ok(engine) => engine,
                    Err(poisoned) => poisoned.into_inner(),
                };
                engine.active().and_then(|pointer| engine.web_dir(&pointer))
            };
            if let Some(root) = pack_root {
                if let Some(bytes) = serve_from_pack(&root, &path) {
                    return tauri::http::Response::builder()
                        .status(200)
                        .header("Content-Type", content_type(&path))
                        .header("Cache-Control", "no-store")
                        .body(bytes)
                        .expect("static response");
                }
            }
            // No active pack, or the pack does not have this file: the assets
            // compiled into the shell are the floor (docs/48 §3).
            if let Some(asset) = app.asset_resolver().get(path.clone()) {
                return tauri::http::Response::builder()
                    .status(200)
                    .header("Content-Type", asset.mime_type)
                    .header("Cache-Control", "no-store")
                    .body(asset.bytes)
                    .expect("static response");
            }
            tauri::http::Response::builder()
                .status(404)
                .header("Content-Type", "text/plain; charset=utf-8")
                .body(b"not found".to_vec())
                .expect("static response")
        })
        .on_page_load(|webview, payload| {
            if let tauri::webview::PageLoadEvent::Finished = payload.event() {
                let app = webview.app_handle();
                let state = app.state::<UpdateState>();
                let engine = match state.0.lock() {
                    Ok(engine) => engine,
                    Err(poisoned) => poisoned.into_inner(),
                };
                if let Err(err) = engine.confirm_boot() {
                    eprintln!("[maestro-update] confirm_boot failed: {err}");
                }
            }
        })
        .setup(|app| {
            let dir = runtime_dir(app.handle())?;
            // The updater owns its own subtree of the runtime directory and is
            // created before the window so the protocol handler always has it.
            let data_dir = app
                .path()
                .app_local_data_dir()
                .map_err(|err| format!("app_local_data_dir: {err}"))?;
            let engine = update::Engine::new(&data_dir, None)
                .map_err(|err| format!("updater init: {err}"))?;
            let boot = engine
                .prepare_boot()
                .map_err(|err| format!("updater boot: {err}"))?;
            if let Some(pointer) = &boot.promoted {
                eprintln!(
                    "[maestro-update] activated {} {}",
                    pointer.release_id, pointer.runtime_version
                );
            }
            if let Some(pointer) = &boot.rolled_back {
                eprintln!("[maestro-update] rolled back to {}", pointer.release_id);
            }
            match &boot.active {
                Some(pointer) => eprintln!(
                    "[maestro-update] serving {} {}",
                    pointer.release_id, pointer.runtime_version
                ),
                None => eprintln!("[maestro-update] serving built-in UI"),
            }
            let engine = std::sync::Arc::new(std::sync::Mutex::new(engine));
            app.manage(UpdateState(std::sync::Arc::clone(&engine)));
            // The window is created here rather than from tauri.conf.json so the
            // URL can point at the `maestro://` scheme that serves the active pack.
            let url = "maestro://localhost/index.html"
                .parse()
                .map_err(|err| format!("update url: {err}"))?;
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
                .title("Maestro Desktop Client")
                .inner_size(1280.0, 800.0)
                .resizable(true)
                .build()?;
            // One Supervisor instance is shared by the system bridge and the
            // db.* commands: exactly one 015 spawn gate for the whole app.
            let supervisor = Arc::new(Supervisor::new(dir));
            app.manage(Arc::clone(&supervisor));
            let startup_supervisor = Arc::clone(&supervisor);
            app.manage(Arc::new(DaemonBridge::new(supervisor)));
            // RQO920 / PRD-CLI-001: bring the daemon up on startup instead of
            // waiting for a front-end button. A cold launch is an explicit
            // restart request, so prepare_launch() clears a `stopped`
            // publication left by the previous graceful shutdown; the same
            // idempotent 015 spawn gate `system.getStatus` then decides whether
            // to spawn. Crash/stale evidence is still preserved (AC-02), and a
            // fresh publication is still attached to without a second daemon.
            // ensure_running() may wait up to SPAWN_WAIT_MS for the runtime
            // publication, so it must run off the UI thread.
            tauri::async_runtime::spawn_blocking(move || {
                startup_supervisor.prepare_launch();
                startup_supervisor.ensure_running();
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            system_get_status,
            system_get_version,
            system_shutdown,
            db_get_status,
            db_migrate,
            db_backup,
            db_restore,
            event_replay,
            cli_scan,
            cli_list,
            agent_client_list,
            work_item_create,
            work_item_list,
            work_item_set_status,
            role_create,
            role_list,
            role_get,
            role_publish,
            role_update_draft,
            team_create,
            team_list,
            team_get,
            team_publish,
            employee_create,
            employee_list,
            employee_get,
            employee_disable,
            workflow_create,
            workflow_list,
            workflow_get,
            workflow_publish,
            workflow_validate,
            iteration_create,
            iteration_list,
            iteration_get,
            iteration_transition,
            development_task_create_batch,
            development_task_list,
            development_task_get,
            development_task_claim,
            development_task_transition,
            development_task_release_claim,
            repository_add,
            repository_list,
            repository_get,
            workspace_create,
            workspace_list,
            workspace_get,
            workspace_capture,
            workspace_remove,
            artifact_register,
            artifact_list,
            artifact_get,
            artifact_open,
            handoff_list,
            handoff_get,
            handoff_accept,
            handoff_consume,
            defect_create,
            defect_get,
            defect_list,
            defect_triage,
            rework_create_cycle,
            rework_get,
            rework_list,
            rework_transition,
            execution_create_plan,
            execution_validate_plan,
            execution_create_run,
            workflow_run_cancel,
            execution_dispatch_prompt,
            workflow_run_list,
            execution_log_list,
            builtin_job_adopt,
            builtin_job_list,
            team_remove_member,
            work_item_bind_revisions,
            workflow_set_node_role,
            cli_register,
            workflow_update_draft,
            workflow_deprecate,
            builtin_workflow_list,
            builtin_workflow_adopt
        ])
        .run(tauri::generate_context!())
        .expect("error while running Maestro Desktop Client");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn empty_runtime_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-015-lib-{tag}-{}-{}",
            std::process::id(),
            runtime::now_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn build_identity_is_traceable_to_the_build() {
        let identity = build_identity();
        assert_eq!(identity.app, "maestro-desktop");
        assert_eq!(identity.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(identity.commit.len(), 40);
        assert!(identity.commit.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!identity.build_id.is_empty());
        assert_eq!(identity.contract_version, "1.12.0");
        assert_eq!(identity.data_source, "TAURI_IPC_REAL");
        assert_eq!(identity.mock_mode, "DISABLED");
    }

    #[test]
    fn release_shell_hides_the_windows_console() {
        // RQO920: source-text guard in the style of the generate_handler!
        // guard below. include_str! pins the shipped main.rs at compile time.
        let main_rs = include_str!("main.rs");
        let attribute = "#![cfg_attr(not(debug_assertions), windows_subsystem = \"windows\")]";
        assert!(
            main_rs.contains(attribute),
            "main.rs must declare {attribute} for release builds"
        );
        let before_main = main_rs.split("fn main()").next().unwrap_or("");
        assert!(
            before_main.contains(attribute),
            "windows_subsystem must be an inner attribute above fn main"
        );
        assert!(
            !main_rs.contains("windows_subsystem = \"console\""),
            "the shell must never force the console subsystem"
        );
    }

    #[test]
    fn startup_brings_up_the_daemon_off_the_ui_thread() {
        // RQO920: the setup closure must auto-start through the same 015 spawn
        // gate and must not block the window for the publication wait.
        let lib_rs = include_str!("lib.rs");
        let setup = lib_rs
            .split(".setup(|app| {")
            .nth(1)
            .unwrap_or_else(|| panic!("setup closure is missing"))
            .split("Ok(())")
            .next()
            .unwrap_or("");
        assert!(
            setup.contains("ensure_running()"),
            "startup must call the one spawn gate"
        );
        assert!(
            setup.contains("spawn_blocking"),
            "startup spawn must not block the UI thread"
        );
    }

    #[test]
    fn build_commit_and_rerun_conditions_are_traceable() {
        // MAESTRO_COMMIT is injected by build.rs from `git rev-parse HEAD`;
        // never hardcode the SHA — only its shape is an invariant.
        let commit = env!("MAESTRO_COMMIT");
        assert_eq!(
            commit.len(),
            40,
            "MAESTRO_COMMIT must be a 40-character git SHA"
        );
        assert!(
            commit.chars().all(|c| c.is_ascii_hexdigit()),
            "MAESTRO_COMMIT must be lowercase/uppercase hex only: {commit}"
        );

        // build.rs must watch the real git HEAD (and its ref) so a new commit
        // re-runs the script; otherwise the release exe keeps a stale SHA.
        let rerun = env!("MAESTRO_RERUN_CONDITIONS");
        assert!(
            rerun.contains("cargo:rerun-if-changed="),
            "no rerun-if-changed directive was recorded: {rerun}"
        );
        assert!(
            rerun.contains("HEAD"),
            "git HEAD path missing from build-script rerun conditions: {rerun}"
        );
    }

    #[test]
    fn correlation_id_fits_the_contract_id_constraints() {
        let id = correlation_id();
        assert!(id.len() >= 8 && id.len() <= 128, "unexpected id: {id}");
        assert!(id.starts_with("cid-"));
        assert_ne!(id, correlation_id());
    }

    #[test]
    fn contract_probe_error_and_stdout_log_share_the_same_correlation_id() {
        let id = correlation_id();
        let bridge = DaemonBridge::new(Arc::new(Supervisor::new(empty_runtime_dir("probe"))));
        let error = bridge
            .status(Some(id.clone()), None)
            .expect_err("probe must be rejected");
        assert_eq!(error.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(error.correlation_id, id);
        assert!(error.retryable);
        assert!(error.message.contains("diagnostic_probe"));

        let line = probe_error_log_line(&error.correlation_id);
        assert!(
            line.contains(&id),
            "stdout log must carry the UI correlation id"
        );
        assert!(line.contains("command=system.getStatus"));
        assert!(line.contains("outcome=error"));
        assert!(!line.to_ascii_lowercase().contains("secret"));
        assert!(!line.to_ascii_lowercase().contains("token"));
    }

    #[test]
    fn normal_status_keeps_the_verified_success_log_format() {
        let bridge = DaemonBridge::new(Arc::new(Supervisor::new(empty_runtime_dir("status"))));
        let status = bridge
            .status(None, None)
            .expect("normal getStatus must succeed");
        let line = success_log_line(&status);
        assert!(line.contains(&status.correlation_id));
        assert!(line.contains("command=system.getStatus"));
        assert!(line.contains("daemon_state=DISCONNECTED"));
        assert!(line.contains("active_runs=0"));
        assert_eq!(status.active_runs, 0);
        // No daemon was ever started for this runtime directory, and the real
        // reason says exactly that instead of a hardcoded constant.
        assert_eq!(status.daemon_state, "DISCONNECTED");
        assert_eq!(status.reason, "no_runtime_file");
        assert_eq!(status.instance_id, None);
    }

    #[test]
    fn tc106_shutdown_result_carries_the_id_used_in_both_logs() {
        let bridge =
            DaemonBridge::new(Arc::new(Supervisor::new(empty_runtime_dir("shutdown-cid"))));
        // No publication: the idempotent ALREADY_STOPPED path still has to be
        // reconcilable from the UI against the desktop log line.
        let result = bridge
            .shutdown("graceful", "cid-key")
            .expect("shutdown without a daemon is idempotent");
        assert_eq!(result.state, "ALREADY_STOPPED");
        let cid = result
            .correlation_id
            .clone()
            .expect("OperationResult must carry the command correlation id");
        assert!(cid.starts_with("cid-"));
        let wire = serde_json::to_value(&result).expect("serialise OperationResult");
        assert_eq!(wire["correlation_id"], serde_json::Value::from(cid.clone()));
        let line = shutdown_log_line("already_stopped", &cid, &result.state);
        assert!(
            line.contains(&cid),
            "stdout log and result must share the id"
        );
        assert!(line.contains("command=system.shutdown"));
        assert!(!line.to_ascii_lowercase().contains("token"));
    }

    #[test]
    fn tc043_daemon_unavailable_mapping_is_stable_and_retryable() {
        let error = daemon_unavailable_error("shutdown_completed", "cid-016-unavailable-00000001");
        assert_eq!(error.code, "DAEMON_UNAVAILABLE");
        assert!(error.retryable);
        assert_eq!(error.correlation_id, "cid-016-unavailable-00000001");
        assert!(error.message.contains("shutdown_completed"));
        let line = daemon_unavailable_log_line("db.restore", &error.correlation_id);
        assert!(line.contains("command=db.restore"));
        assert!(line.contains("outcome=error"));
        assert!(line.contains("code=DAEMON_UNAVAILABLE"));
        assert!(line.contains(&error.correlation_id));
    }

    #[test]
    fn tc043_tauri_confirm_rejection_is_logged_with_the_same_correlation_id() {
        let line = restore_confirm_rejection_log_line("cid-016-confirm-reject-00000001");
        assert!(line.contains("command=db.restore"));
        assert!(line.contains("outcome=error"));
        assert!(line.contains("code=IPC_INVALID_ARGUMENT"));
        assert!(line.contains("correlation_id=cid-016-confirm-reject-00000001"));
        assert!(!line.to_ascii_lowercase().contains("token"));
        assert!(!line.to_ascii_lowercase().contains("secret"));
    }

    #[test]
    fn tc043_a_daemon_this_app_saw_die_is_not_silently_restarted() {
        let dir = empty_runtime_dir("respawn");
        // A publication older than the stale threshold: the process is gone.
        let runtime = runtime::DaemonRuntime {
            schema: runtime::RUNTIME_SCHEMA.to_string(),
            instance_id: "inst-dead".to_string(),
            pid: 1,
            parent_pid: 1,
            session_id: "sess".to_string(),
            port: 1,
            token: "t0ken".to_string(),
            started_at: "2026-12-08T00:00:00Z".to_string(),
            heartbeat_seq: 3,
            heartbeat_at: "2026-12-08T00:00:03Z".to_string(),
            updated_at_ms: runtime::now_ms() - 10_000,
            last_idempotency_key: None,
            stopped: false,
        };
        runtime::write_runtime_atomic(&dir, &runtime).expect("publish");
        let supervisor = Arc::new(Supervisor::new(dir.clone()));
        assert_eq!(supervisor.ensure_running(), None);
        let bridge = DaemonBridge::new(Arc::clone(&supervisor));
        let status = bridge.status(None, None).expect("status");
        assert_eq!(status.daemon_state, "DISCONNECTED");
        assert_eq!(status.reason, "heartbeat_stale");
        // The dead identity is still reported: nothing is invented, nothing hidden.
        assert_eq!(status.instance_id.as_deref(), Some("inst-dead"));
        assert_eq!(status.heartbeat_seq, Some(3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // TASK-I1.1-010 / TC-038: one UI operation reconciles across Desktop
    // response, desktop stdout and the daemon log (the latter is covered by
    // supervisor_live.rs). The additive metadata never replaces the cid.
    #[test]
    fn tc038_status_result_and_desktop_log_share_cid_and_causation() {
        let bridge = DaemonBridge::new(Arc::new(Supervisor::new(empty_runtime_dir("tc038-ok"))));
        let status = bridge.status(None, None).expect("status");
        let line = success_log_line(&status);
        assert_eq!(status.log_schema, log_schema::VERSION);
        assert!(status.causation_id.starts_with("cause-command-"));
        assert!(line.contains(&format!("correlation_id={}", status.correlation_id)));
        assert!(line.contains(&format!("causation_id={}", status.causation_id)));
        assert!(line.contains(&format!("log_schema={}", log_schema::VERSION)));
        assert_eq!(
            line.matches("correlation_id=").count(),
            1,
            "one log line must carry exactly one correlation_id field"
        );
        let wire = serde_json::to_value(&status).expect("serialise SystemStatus");
        assert_eq!(
            wire["correlation_id"],
            serde_json::Value::from(status.correlation_id.clone())
        );
        assert_eq!(
            wire["causation_id"],
            serde_json::Value::from(status.causation_id.clone())
        );
        assert_eq!(
            wire["log_schema"],
            serde_json::Value::from(log_schema::VERSION)
        );
    }

    #[test]
    fn tc038_probe_failure_and_recovery_keep_distinct_fresh_ids() {
        let bridge = DaemonBridge::new(Arc::new(Supervisor::new(empty_runtime_dir("tc038-fail"))));
        let failed = bridge
            .status(Some("cid-010-probe-00000001".to_string()), None)
            .expect_err("probe must fail");
        let failed_line = probe_error_log_line(&failed.correlation_id);
        assert!(failed_line.contains("correlation_id=cid-010-probe-00000001"));
        assert!(failed_line.contains("cause-command-"));
        let recovered = bridge.status(None, None).expect("recovery status");
        assert_ne!(recovered.correlation_id, failed.correlation_id);
        assert_ne!(recovered.causation_id, failed.correlation_id);
        let recovered_line = success_log_line(&recovered);
        assert!(recovered_line.contains(&recovered.causation_id));
        assert!(!recovered_line.to_ascii_lowercase().contains("token"));
    }

    #[test]
    fn tc038_boundary_invalid_cid_becomes_a_placeholder_not_a_leaked_value() {
        let line = probe_error_log_line("short");
        assert!(line.contains("causation_id=cause-command-unavailable"));
        assert!(line.contains("log_schema=maestro.log/1.6.0"));
        assert!(line.contains("correlation_id=short"));
        assert_eq!(
            redact_diagnostic_text("token=SENSITIVE-010 secret=\"SENSITIVE-010\"")
                .matches("[REDACTED]")
                .count(),
            2,
            "both credential markers must be redacted"
        );
        assert!(!redact_diagnostic_text("token=SENSITIVE-010").contains("SENSITIVE-010"));
    }

    // ------------------------------------------------------------------
    // TASK-I1.1-006: `event.replay` page validation and the additive
    // `event_cursor` / `last_append` / `outbox` status extras.
    // ------------------------------------------------------------------

    fn event_page(cursors: &[i64]) -> Value {
        json!({
            "events": cursors
                .iter()
                .map(|cursor| json!({
                    "event_id": format!("evt-{cursor:064x}"),
                    "cursor": cursor,
                    "event_type": "daemon.health.changed",
                    "aggregate_type": "daemon",
                    "aggregate_id": "inst-2f3a-91bc",
                    "correlation_id": "cid-006-lib-0000001",
                    "causation_id": "cause-event-0123456789abcdef",
                    "source": "maestro-daemon",
                    "occurred_at": "2026-12-12T00:00:00Z",
                    "payload": {"previous_state": "RUNNING", "state": "RUNNING"},
                }))
                .collect::<Vec<_>>(),
            "next_cursor": cursors.last().copied().unwrap_or(0),
        })
    }

    #[test]
    fn tc041_success_a_page_is_accepted_only_when_its_cursors_advance() {
        let cid = "cid-006-lib-0000001";
        let parsed: EventPageView =
            serde_json::from_value(event_page(&[1, 2, 4])).expect("the declared shape parses");
        let accepted = validate_event_page(parsed, cid).expect("an advancing page is valid");
        assert_eq!(accepted.next_cursor, 4);
        assert_eq!(accepted.events.len(), 3);

        let repeated: EventPageView =
            serde_json::from_value(event_page(&[1, 1])).expect("fields are declared");
        assert!(
            validate_event_page(repeated, cid).is_err(),
            "a repeated cursor must be rejected"
        );
        let descending: EventPageView =
            serde_json::from_value(event_page(&[3, 2])).expect("fields are declared");
        assert!(validate_event_page(descending, cid).is_err());

        let mut behind = event_page(&[1, 4]);
        behind["next_cursor"] = json!(2);
        let behind: EventPageView = serde_json::from_value(behind).expect("fields are declared");
        assert!(
            validate_event_page(behind, cid).is_err(),
            "next_cursor may not fall behind the last returned cursor"
        );
    }

    #[test]
    fn tc041_failure_an_undeclared_envelope_field_cannot_reach_the_ui() {
        let mut page = event_page(&[1]);
        page["events"][0]["idempotency_key"] = json!("idem-x");
        assert!(
            serde_json::from_value::<EventPageView>(page).is_err(),
            "additionalProperties:false on EventEnvelope must be enforced"
        );
        let mut page = event_page(&[1]);
        page["total"] = json!(1);
        assert!(
            serde_json::from_value::<EventPageView>(page).is_err(),
            "additionalProperties:false on EventPage must be enforced"
        );
        // `payload` is a JSON value for serde; the semantic object check is
        // part of `validate_event_page`, so it is asserted there.
        let mut page = event_page(&[1]);
        page["events"][0]["payload"] = json!("not-an-object");
        let parsed: EventPageView =
            serde_json::from_value(page).expect("payload type is checked semantically");
        assert!(validate_event_page(parsed, "cid-006-lib-0000004").is_err());
    }

    /// G-CLIENT round 20261212T root cause, pinned at the Rust boundary: a daemon
    /// page that *omits* the optional envelope keys must reach the UI with those
    /// keys absent, never with an invented `null`. `#[serde(default)]` alone only
    /// helps deserialisation, so the view must also skip serialising `None`;
    /// otherwise `src/src/shared/api/ipc.ts` fails every replay with
    /// `schema_version must be an integer >= 1`.
    #[test]
    fn tc041_success_an_omitted_optional_envelope_field_is_not_emitted_as_null() {
        let cid = "cid-006-lib-0000005";
        // Exactly what the daemon emits when contract_version / schema_version /
        // causation_id are absent: the required keys plus one nullable id.
        let daemon_page = json!({
            "events": [{
                "event_id": format!("evt-{:064x}", 1),
                "cursor": 1,
                "event_type": "daemon.health.changed",
                "aggregate_type": "daemon",
                "aggregate_id": "inst-2f3a-91bc",
                "correlation_id": cid,
                "source": "maestro-daemon",
                "occurred_at": "2026-12-12T00:00:00Z",
                "payload": {"previous_state": "RUNNING", "state": "RUNNING"},
            }],
            "next_cursor": 1,
        });
        let page: EventPageView = serde_json::from_value(daemon_page).expect("declared shape");
        let validated =
            validate_event_page(page, cid).expect("an omitted optional field is a valid page");
        let wire = serde_json::to_string(&validated).expect("the page serialises for the UI");

        // No omitted optional is invented as null — not by name, and not at all.
        for key in [
            "schema_version",
            "contract_version",
            "causation_id",
            "correlation_id",
        ] {
            assert!(
                !wire.contains(&format!("\"{key}\":null")),
                "{key} must be omitted, never serialised as null: {wire}"
            );
        }
        assert!(
            !wire.contains(":null"),
            "a page whose optionals are all absent must carry no null value: {wire}"
        );

        // Round-trip through the same JSON shape the frontend validates: absent
        // stays absent and reparses to None for every optional field.
        let reparsed: EventPageView =
            serde_json::from_str(&wire).expect("the emitted wire form is the declared shape");
        assert_eq!(reparsed, validated, "the wire form round-trips unchanged");
        let envelope = &reparsed.events[0];
        assert_eq!(envelope.schema_version, None);
        assert_eq!(envelope.contract_version, None);
        assert_eq!(envelope.causation_id, None);

        // No over-skipping: a present optional is still serialised.
        let mut with_optionals = reparsed;
        with_optionals.events[0].schema_version = Some(1);
        with_optionals.events[0].contract_version = Some("1.6.0".to_string());
        let wire_with =
            serde_json::to_string(&with_optionals).expect("the page serialises for the UI");
        assert!(wire_with.contains("\"schema_version\":1"), "{wire_with}");
        assert!(
            wire_with.contains("\"contract_version\":\"1.6.0\""),
            "{wire_with}"
        );
    }

    #[test]
    fn tc026_boundary_replay_may_start_only_a_daemon_that_is_not_working() {
        for reason in ["no_runtime_file", "shutdown_completed", "heartbeat_stale"] {
            assert!(
                replay_may_start_daemon(reason),
                "{reason} may start a daemon"
            );
        }
        for reason in [
            "crash_suppressed",
            "connect_refused",
            "probe_timeout",
            "lock_held",
            "spawn_failed",
        ] {
            assert!(
                !replay_may_start_daemon(reason),
                "{reason} must never spawn a second daemon"
            );
        }
    }

    #[test]
    fn tc024_status_extras_are_omitted_when_absent_and_serialised_when_present() {
        let health = Health {
            daemon_state: "RUNNING",
            reason: "ok",
            active_runs: 0,
            db_state: "READY".to_string(),
            scan_state: None,
            instance_id: Some("inst-2f3a-91bc".to_string()),
            pid: Some(42),
            parent_pid: Some(7),
            heartbeat_seq: Some(17),
            heartbeat_at: Some("2026-12-12T00:00:17Z".to_string()),
            started_at: Some("2026-12-12T00:00:00Z".to_string()),
            uptime_ms: Some(17_000),
            event_cursor: None,
            last_append: None,
            outbox: None,
        };
        let bare = serde_json::to_value(SystemStatus::from_health(
            health.clone(),
            "cid-006-lib-0000002".to_string(),
        ))
        .expect("status serialises");
        assert!(bare.get("event_cursor").is_none());
        assert!(bare.get("last_append").is_none());
        assert!(bare.get("outbox").is_none());

        let with_extras = serde_json::to_value(SystemStatus::from_health(
            Health {
                event_cursor: Some(42),
                last_append: Some(LastAppend {
                    event_id:
                        "evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168"
                            .to_string(),
                    outcome: "duplicate".to_string(),
                    cursor: 42,
                }),
                outbox: Some(vec![OutboxEntry {
                    outbox_id:
                        "obx-evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168"
                            .to_string(),
                    action: "daemon.health.changed".to_string(),
                    state: "processing".to_string(),
                    attempts: 0,
                    lease_owner_present: true,
                    delivered_at: None,
                }]),
                ..health
            },
            "cid-006-lib-0000003".to_string(),
        ))
        .expect("status serialises");
        assert_eq!(with_extras["event_cursor"], 42);
        assert_eq!(with_extras["last_append"]["outcome"], "duplicate");
        assert_eq!(with_extras["outbox"][0]["lease_owner_present"], true);
        assert!(with_extras["outbox"][0].get("payload_json").is_none());
    }

    // ------------------------------------------------------------------
    // TASK-I1.1-013: the Tauri-layer argument pre-validation of the three
    // discovery commands. A rejected argument never reaches the daemon.
    // ------------------------------------------------------------------

    #[test]
    fn tc052_cli_scan_arguments_are_bounded_like_the_daemon_arm() {
        let ok = validate_cli_scan_arguments(
            Some("incremental".to_string()),
            Some("op-key".to_string()),
            None,
        )
        .expect("a minimal scan is valid");
        assert_eq!(
            ok,
            (
                "incremental".to_string(),
                "op-key".to_string(),
                Vec::<String>::new()
            )
        );

        let (_, _, paths) = validate_cli_scan_arguments(
            Some("full".to_string()),
            Some("op-key".to_string()),
            Some(vec!["/tmp/a".to_string(), "/tmp/b".to_string()]),
        )
        .expect("extra roots are valid");
        assert_eq!(paths, vec!["/tmp/a".to_string(), "/tmp/b".to_string()]);

        for (mode, key, paths) in [
            (Some("deep".to_string()), Some("op-key".to_string()), None),
            (
                Some("incremental".to_string()),
                Some("  ".to_string()),
                None,
            ),
            (None, Some("op-key".to_string()), None),
            (
                Some("full".to_string()),
                Some("op-key".to_string()),
                Some(vec!["".to_string()]),
            ),
        ] {
            assert!(
                validate_cli_scan_arguments(mode, key, paths).is_err(),
                "an out-of-contract scan argument must be rejected"
            );
        }
        let overflow: Vec<String> = (0..=CLI_SCAN_MAX_INCLUDE_PATHS)
            .map(|index| format!("/tmp/root-{index}"))
            .collect();
        assert!(
            validate_cli_scan_arguments(
                Some("full".to_string()),
                Some("op-key".to_string()),
                Some(overflow)
            )
            .is_err(),
            "include_paths accepts at most 8 roots"
        );
    }

    #[test]
    fn tc052_cli_list_arguments_map_to_the_daemon_filters() {
        let (state, enabled) = validate_cli_list_arguments(None, None).expect("no filter is valid");
        assert_eq!(state, None);
        assert!(!enabled);
        let (state, enabled) = validate_cli_list_arguments(Some("healthy".to_string()), Some(true))
            .expect("declared filters are valid");
        assert_eq!(state.as_deref(), Some("healthy"));
        assert!(enabled);
        assert!(validate_cli_list_arguments(Some("excellent".to_string()), None).is_err());
    }

    #[test]
    fn tc052_agent_client_list_arguments_map_to_the_daemon_filters() {
        let (kind, state, missing, limit) =
            validate_agent_client_list_arguments(None, None, None, None)
                .expect("no filter is valid");
        assert_eq!(kind, None);
        assert_eq!(state, None);
        assert!(!missing);
        assert_eq!(limit, None);
        let (kind, state, missing, limit) = validate_agent_client_list_arguments(
            Some("desktop_app".to_string()),
            Some("available".to_string()),
            Some(true),
            Some(10),
        )
        .expect("declared filters are valid");
        assert_eq!(kind.as_deref(), Some("desktop_app"));
        assert_eq!(state.as_deref(), Some("available"));
        assert!(missing);
        assert_eq!(limit, Some(10));
        for (kind, state, missing, limit) in [
            (Some("saas_service".to_string()), None, None, None),
            (None, Some("perfect".to_string()), None, None),
            (None, None, None, Some(0)),
            (None, None, None, Some(AGENT_CLIENT_LIST_MAX_LIMIT + 1)),
        ] {
            assert!(
                validate_agent_client_list_arguments(kind, state, missing, limit).is_err(),
                "an out-of-contract list argument must be rejected"
            );
        }
    }
}

#[cfg(test)]
mod acl_tests {
    use std::fs;
    use std::path::PathBuf;

    // The exact command surface: the three TASK-I1.1-015 system commands,
    // the four additive DB diagnostics commands of TASK-I1.1-016, the
    // read-only `event.replay` (TASK-I1.1-006), the three discovery commands
    // of TASK-I1.1-013, the two M0 D5 work item commands of contract 1.7.0,
    // the M0 D8 additive `workItem.setStatus`, and the three M0 D6 dispatch
    // commands (one additive `execution.*` write plus the already-declared
    // `workflowRun.list` / `executionLog.list`).
    // `event.subscribe` is deliberately NOT here: it is declared in the
    // contract but unimplemented, so it stays unreachable.
    const COMMANDS: [&str; 83] = [
        "system.getStatus",
        "system.getVersion",
        "system.shutdown",
        "db.getStatus",
        "db.migrate",
        "db.backup",
        "db.restore",
        "event.replay",
        "cli.scan",
        "cli.list",
        "agentClient.list",
        "workItem.create",
        "workItem.list",
        "workItem.setStatus",
        "role.create",
        "role.list",
        "role.get",
        "role.publish",
        "role.updateDraft",
        "team.create",
        "team.list",
        "team.get",
        "team.publish",
        "employee.create",
        "employee.list",
        "employee.get",
        "employee.disable",
        "workflow.create",
        "workflow.list",
        "workflow.get",
        "workflow.publish",
        "workflow.validate",
        "iteration.create",
        "iteration.list",
        "iteration.get",
        "iteration.transition",
        "developmentTask.createBatch",
        "developmentTask.list",
        "developmentTask.get",
        "developmentTask.claim",
        "developmentTask.transition",
        "developmentTask.releaseClaim",
        "repository.add",
        "repository.list",
        "repository.get",
        "workspace.create",
        "workspace.list",
        "workspace.get",
        "workspace.capture",
        "workspace.remove",
        "artifact.register",
        "artifact.list",
        "artifact.get",
        "artifact.open",
        "handoff.list",
        "handoff.get",
        "handoff.accept",
        "handoff.consume",
        "defect.create",
        "defect.get",
        "defect.list",
        "defect.triage",
        "rework.createCycle",
        "rework.get",
        "rework.list",
        "rework.transition",
        "execution.createPlan",
        "execution.validatePlan",
        "execution.createRun",
        "workflowRun.cancel",
        "execution.dispatchPrompt",
        "workflowRun.list",
        "executionLog.list",
        "builtinJob.adopt",
        "builtinJob.list",
        "team.removeMember",
        "workItem.bindRevisions",
        "workflow.setNodeRole",
        "cli.register",
        "workflow.updateDraft",
        "workflow.deprecate",
        "builtinWorkflow.list",
        "builtinWorkflow.adopt",
    ];
    // The autogenerated identifiers contain a dot, which Tauri 2.11 rejects in
    // capability references; these aliases grant the same commands only.
    const ALIASES: [&str; 83] = [
        "allow-system-get-status",
        "allow-system-get-version",
        "allow-system-shutdown",
        "allow-db-get-status",
        "allow-db-migrate",
        "allow-db-backup",
        "allow-db-restore",
        "allow-event-replay",
        "allow-cli-scan",
        "allow-cli-list",
        "allow-agent-client-list",
        "allow-work-item-create",
        "allow-work-item-list",
        "allow-work-item-set-status",
        "allow-role-create",
        "allow-role-list",
        "allow-role-get",
        "allow-role-publish",
        "allow-role-update-draft",
        "allow-team-create",
        "allow-team-list",
        "allow-team-get",
        "allow-team-publish",
        "allow-employee-create",
        "allow-employee-list",
        "allow-employee-get",
        "allow-employee-disable",
        "allow-workflow-create",
        "allow-workflow-list",
        "allow-workflow-get",
        "allow-workflow-publish",
        "allow-workflow-validate",
        "allow-iteration-create",
        "allow-iteration-list",
        "allow-iteration-get",
        "allow-iteration-transition",
        "allow-development-task-create-batch",
        "allow-development-task-list",
        "allow-development-task-get",
        "allow-development-task-claim",
        "allow-development-task-transition",
        "allow-development-task-release-claim",
        "allow-repository-add",
        "allow-repository-list",
        "allow-repository-get",
        "allow-workspace-create",
        "allow-workspace-list",
        "allow-workspace-get",
        "allow-workspace-capture",
        "allow-workspace-remove",
        "allow-artifact-register",
        "allow-artifact-list",
        "allow-artifact-get",
        "allow-artifact-open",
        "allow-handoff-list",
        "allow-handoff-get",
        "allow-handoff-accept",
        "allow-handoff-consume",
        "allow-defect-create",
        "allow-defect-get",
        "allow-defect-list",
        "allow-defect-triage",
        "allow-rework-create-cycle",
        "allow-rework-get",
        "allow-rework-list",
        "allow-rework-transition",
        "allow-execution-create-plan",
        "allow-execution-validate-plan",
        "allow-execution-create-run",
        "allow-workflow-run-cancel",
        "allow-execution-dispatch-prompt",
        "allow-workflow-run-list",
        "allow-execution-log-list",
        "allow-builtin-job-adopt",
        "allow-builtin-job-list",
        "allow-team-remove-member",
        "allow-work-item-bind-revisions",
        "allow-workflow-set-node-role",
        "allow-cli-register",
        "allow-workflow-update-draft",
        "allow-workflow-deprecate",
        "allow-builtin-workflow-list",
        "allow-builtin-workflow-adopt",
    ];

    fn acl_allows(permissions: &[String], alias: &str) -> bool {
        permissions.iter().any(|permission| permission == alias)
    }

    fn all_bracketed_strings(text: &str, marker: &str, label: &str) -> Vec<Vec<String>> {
        let mut result = Vec::new();
        let mut rest = text;
        while let Some(position) = rest.find(marker) {
            let after = &rest[position + marker.len()..];
            let end = after
                .find(']')
                .unwrap_or_else(|| panic!("{label} array is unterminated"));
            result.push(
                after[..end]
                    .split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(|value| value.trim_matches('"').to_owned())
                    .collect(),
            );
            rest = &after[end + 1..];
        }
        assert!(!result.is_empty(), "{label} is missing");
        result
    }

    fn all_identifier_values(text: &str) -> Vec<String> {
        let marker = "identifier = \"";
        let mut result = Vec::new();
        let mut rest = text;
        while let Some(position) = rest.find(marker) {
            let after = &rest[position + marker.len()..];
            let end = after
                .find('"')
                .unwrap_or_else(|| panic!("unterminated permission identifier"));
            result.push(after[..end].to_owned());
            rest = &after[end + 1..];
        }
        result
    }

    /// The functions registered by `tauri::generate_handler![...]`, in order.
    fn generate_handler_identifiers(text: &str) -> Vec<String> {
        let marker = "tauri::generate_handler![";
        let start = text
            .find(marker)
            .unwrap_or_else(|| panic!("generate_handler! is missing"))
            + marker.len();
        let rest = &text[start..];
        let end = rest
            .find(']')
            .unwrap_or_else(|| panic!("generate_handler! is unterminated"));
        rest[..end]
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// `(function name, command name)` for every `#[command(rename = <name>)]`
    /// attribute. The function is the first `fn` that follows the attribute.
    fn command_renames(text: &str) -> Vec<(String, String)> {
        let marker = "#[command(rename = \"";
        let mut result = Vec::new();
        let mut rest = text;
        while let Some(position) = rest.find(marker) {
            let after = &rest[position + marker.len()..];
            let end = after
                .find('"')
                .unwrap_or_else(|| panic!("unterminated command rename"));
            let command = after[..end].to_owned();
            let tail = &after[end..];
            let fn_position = tail
                .find("fn ")
                .unwrap_or_else(|| panic!("command {command} has no fn"));
            let after_fn = &tail[fn_position + 3..];
            let name_end = after_fn
                .find(|character: char| !(character.is_alphanumeric() || character == '_'))
                .unwrap_or(after_fn.len());
            result.push((after_fn[..name_end].to_owned(), command));
            rest = &after_fn[name_end..];
        }
        assert!(
            !result.is_empty(),
            "no #[command(rename = ...)] attributes found in lib.rs"
        );
        result
    }

    /// The command surface actually registered by `generate_handler!`.
    ///
    /// Every handler must be a function decorated with `#[command(rename=...)]`,
    /// the two lists must have the same length, and the resulting command names
    /// must be exactly the frozen command set (never a subset).
    fn registered_command_names(lib_rs: &str) -> Result<Vec<String>, String> {
        let handlers = generate_handler_identifiers(lib_rs);
        let renames = command_renames(lib_rs);
        if handlers.len() != renames.len() {
            return Err(format!(
                "{} handlers are registered but {} commands are declared",
                handlers.len(),
                renames.len()
            ));
        }
        let mut registered = Vec::new();
        for handler in &handlers {
            let Some((_, command)) = renames.iter().find(|(name, _)| name == handler) else {
                return Err(format!(
                    "handler {handler} has no #[command(rename = ...)] attribute"
                ));
            };
            registered.push(command.clone());
        }
        if registered != COMMANDS {
            return Err(format!(
                "generate_handler! registers {registered:?}, expected exactly {COMMANDS:?}"
            ));
        }
        Ok(registered)
    }

    #[test]
    fn capabilities_allow_only_the_registered_commands() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let capabilities = fs::read_to_string(root.join("capabilities/system-ipc.json"))
            .expect("capabilities/system-ipc.json is missing");
        let permissions = all_bracketed_strings(
            &capabilities,
            "\"permissions\": [",
            "capabilities permissions",
        )
        .remove(0);
        let expected_permissions: Vec<String> =
            ALIASES.iter().map(|alias| alias.to_string()).collect();
        assert_eq!(
            permissions, expected_permissions,
            "capabilities must grant exactly the registered command aliases"
        );
        assert!(
            permissions.iter().all(|permission| {
                !permission.contains('*') && !permission.starts_with("deny-")
            }),
            "capabilities must not grant wildcard or deny permissions"
        );
        // Genuine negatives: an extra alias must not compare equal to the
        // frozen allowlist, and a declared-but-unimplemented command must stay
        // ungranted.
        let mut widened_permissions = permissions.clone();
        widened_permissions.push("allow-db-extra".to_string());
        assert_ne!(
            widened_permissions, expected_permissions,
            "an extra command alias must be rejected by the capability allowlist"
        );
        assert!(
            !acl_allows(&permissions, "allow-db-extra"),
            "an extra command alias must not be granted by the capability"
        );
        assert!(
            !acl_allows(&permissions, "allow-event-subscribe"),
            "event.subscribe is declared but not implemented; it must stay ungranted"
        );
        assert!(!permissions.iter().any(|alias| alias.contains("subscribe")));

        let build_rs = fs::read_to_string(root.join("build.rs")).expect("build.rs is missing");
        let manifest_commands =
            all_bracketed_strings(&build_rs, ".commands(&[", "AppManifest commands").remove(0);
        assert_eq!(
            manifest_commands, COMMANDS,
            "AppManifest command list drifted from the capabilities allowlist"
        );

        let aliases = fs::read_to_string(root.join("permissions/system-ipc.toml"))
            .expect("permissions/system-ipc.toml is missing");
        assert_eq!(all_identifier_values(&aliases), expected_permissions);
        assert_eq!(
            all_bracketed_strings(&aliases, "commands.allow = [", "alias allow commands"),
            COMMANDS
                .iter()
                .map(|command| vec![command.to_string()])
                .collect::<Vec<_>>()
        );
        assert!(
            !aliases.contains("commands.deny") && !aliases.contains('*'),
            "aliases must not deny commands or use wildcards"
        );

        let generated_dir = root.join("permissions/autogenerated");
        for command in COMMANDS {
            let toml = fs::read_to_string(generated_dir.join(format!("{command}.toml")))
                .unwrap_or_else(|_| panic!("permission for {command} is missing"));
            assert_eq!(
                all_identifier_values(&toml),
                vec![format!("allow-{command}"), format!("deny-{command}")],
                "autogenerated identifiers drifted from the AppManifest commands"
            );
            assert_eq!(
                all_bracketed_strings(&toml, "commands.allow = [", "permission allow commands")
                    .remove(0),
                vec![command.to_owned()]
            );
        }

        // The fifth registration point is `invoke_handler`: parse the real
        // `generate_handler![...]` list out of `src/lib.rs` and require exactly
        // the same registered commands (each handler must carry its `#[command]`).
        // Normalise CRLF to LF before any fixture mutation: a Windows checkout
        // with `core.autocrlf=true` stores this file with CRLF endings, so the
        // `\n`-based patterns below must not depend on the checkout's line
        // endings (CI is LF, the default Windows worktree is CRLF).
        let lib_rs = fs::read_to_string(root.join("src/lib.rs")).expect("src/lib.rs is missing");
        let lib_rs = lib_rs.replace("\r\n", "\n");
        assert_eq!(
            registered_command_names(&lib_rs)
                .expect("generate_handler! must register exactly the contract commands"),
            COMMANDS,
            "the Tauri invoke_handler drifted from the frozen command surface"
        );

        // Genuine negative: registering an extra handler *and* its command
        // attribute must be rejected, not silently accepted as a subset.
        let mut widened_handlers = lib_rs.replace(
            "            builtin_job_adopt,\n            builtin_job_list,\n            team_remove_member,\n            work_item_bind_revisions,\n            workflow_set_node_role,\n            cli_register,\n            workflow_update_draft,\n            workflow_deprecate,\n            builtin_workflow_list,\n            builtin_workflow_adopt\n        ]",
            "            builtin_job_adopt,\n            builtin_job_list,\n            team_remove_member,\n            work_item_bind_revisions,\n            workflow_set_node_role,\n            cli_register,\n            workflow_update_draft,\n            workflow_deprecate,\n            builtin_workflow_list,\n            builtin_workflow_adopt,\n            db_extra\n        ]",
        );
        assert_ne!(
            widened_handlers, lib_rs,
            "the negative test must actually add the extra handler"
        );
        widened_handlers.push_str(
            "\n#[command(rename = \"db.extra\", rename_all = \"snake_case\")]\nasync fn db_extra() {}\n",
        );
        assert!(
            registered_command_names(&widened_handlers).is_err(),
            "an extra registered command must be rejected by the invoke_handler guard"
        );
        // And a declared-but-unimplemented command can never be registered by
        // dropping one of the registered commands: the exact list is compared, not a subset.
        let narrowed = lib_rs.replace(
            "            workflow_run_list,\n            execution_log_list,\n            builtin_job_adopt,\n            builtin_job_list,\n            team_remove_member,\n            work_item_bind_revisions,\n            workflow_set_node_role,\n            cli_register,\n            workflow_update_draft,\n            workflow_deprecate,\n            builtin_workflow_list,\n            builtin_workflow_adopt\n        ]",
            "",
        );
        assert_ne!(narrowed, lib_rs, "the negative test must remove a handler");
        assert!(
            registered_command_names(&narrowed).is_err(),
            "removing a command must be rejected by the invoke_handler guard"
        );
    }
}

#[cfg(test)]
mod update_serve_tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn pack_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "maestro-upd-serve-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("web/assets")).unwrap();
        fs::write(root.join("web/index.html"), b"<html>pack</html>").unwrap();
        fs::write(root.join("web/assets/app.js"), b"console.log(1)").unwrap();
        root.join("web")
    }

    #[test]
    fn serves_files_out_of_the_pack() {
        let web = pack_root("file");
        assert_eq!(
            serve_from_pack(&web, "assets/app.js").unwrap(),
            b"console.log(1)".to_vec()
        );
        let _ = fs::remove_dir_all(web.parent().unwrap());
    }

    #[test]
    fn extensionless_routes_fall_back_to_the_pack_index() {
        let web = pack_root("spa");
        assert_eq!(
            serve_from_pack(&web, "work/items").unwrap(),
            b"<html>pack</html>".to_vec()
        );
        let _ = fs::remove_dir_all(web.parent().unwrap());
    }

    #[test]
    fn missing_files_report_none_so_the_shell_assets_can_answer() {
        let web = pack_root("missing");
        assert!(serve_from_pack(&web, "assets/nope.js").is_none());
        let _ = fs::remove_dir_all(web.parent().unwrap());
    }

    #[test]
    fn traversal_never_leaves_the_pack() {
        let web = pack_root("escape");
        let outside = web.parent().unwrap().parent().unwrap().join("secret.txt");
        fs::write(&outside, b"top secret").unwrap();
        for attempt in [
            "../secret.txt",
            "../../secret.txt",
            "assets/../../../secret.txt",
            "..%2fsecret.txt",
        ] {
            assert!(
                serve_from_pack(&web, attempt).is_none(),
                "{attempt:?} must not be served"
            );
        }
        let _ = fs::remove_dir_all(web.parent().unwrap());
    }

    #[test]
    fn content_types_cover_the_binary_assets_tauri_must_render() {
        assert_eq!(content_type("index.html"), "text/html; charset=utf-8");
        assert_eq!(
            content_type("assets/app.js"),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(content_type("x.css"), "text/css; charset=utf-8");
        assert_eq!(content_type("a.woff2"), "font/woff2");
        assert_eq!(content_type("a.png"), "image/png");
        assert_eq!(content_type("noext"), "application/octet-stream");
    }

    #[test]
    fn a_root_path_resolves_to_the_pack_index() {
        let web: &Path = &pack_root("root");
        assert_eq!(
            serve_from_pack(web, "index.html").unwrap(),
            b"<html>pack</html>".to_vec()
        );
        let _ = fs::remove_dir_all(web.parent().unwrap());
    }
}
