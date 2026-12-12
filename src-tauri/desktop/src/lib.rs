//! Real Tauri v2 desktop shell for Maestro.
//!
//! Only the three commands declared in contracts/commands.yaml are registered
//! (`system.getStatus`, `system.getVersion`, `system.shutdown`). Build identity
//! comes from build.rs (git HEAD, contract file, migrations, build clock); no
//! value is hardcoded in the UI.
//!
//! `system.getStatus` projects the real Daemon: it is a projection of a real
//! JSON-RPC round trip (or a real failure to reach the daemon), never a
//! constant. See `client::Supervisor` for the liveness rules.

pub mod bridge;
mod client;
mod daemon;
mod db;
mod runtime;

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;
use tauri::{command, Manager};

use bridge::DaemonBridge;
use client::{CallFailure, Health, Supervisor, MUTATION_TIMEOUT_MS};
use db::{DbBackupResult, DbMigrateResult, DbRestoreResult, DbStatusResult};
use maestro_daemon::supervisor::{causation_stage, diagnostic_fields, log_schema, sanitize_log_line};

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

/// Runtime directory for the daemon publication.
///
/// Windows: `%LOCALAPPDATA%\local.maestro.desktop\runtime\`. No extra ACL work
/// is done: the file lives in the per-user local app data directory.
fn runtime_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let base = app.path().app_local_data_dir()?;
    Ok(base.join("runtime"))
}

pub fn run() {
    // The same binary is the daemon: `--daemon` never boots a window.
    if let Some(code) = daemon::maybe_run_from_args() {
        std::process::exit(code);
    }
    tauri::Builder::default()
        .setup(|app| {
            let dir = runtime_dir(app.handle())?;
            // One Supervisor instance is shared by the system bridge and the
            // db.* commands: exactly one 015 spawn gate for the whole app.
            let supervisor = Arc::new(Supervisor::new(dir));
            app.manage(Arc::clone(&supervisor));
            app.manage(Arc::new(DaemonBridge::new(supervisor)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            system_get_status,
            system_get_version,
            system_shutdown,
            db_get_status,
            db_migrate,
            db_backup,
            db_restore
        ])
        .run(tauri::generate_context!())
        .expect("error while running Maestro Desktop Client");
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!(identity.contract_version, "1.6.0");
        assert_eq!(identity.data_source, "TAURI_IPC_REAL");
        assert_eq!(identity.mock_mode, "DISABLED");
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
        assert_eq!(wire["correlation_id"], serde_json::Value::from(status.correlation_id.clone()));
        assert_eq!(wire["causation_id"], serde_json::Value::from(status.causation_id.clone()));
        assert_eq!(wire["log_schema"], serde_json::Value::from(log_schema::VERSION));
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
            redact_diagnostic_text("token=SENSITIVE-010 secret=\"SENSITIVE-010\"").matches("[REDACTED]").count(),
            2,
            "both credential markers must be redacted"
        );
        assert!(!redact_diagnostic_text("token=SENSITIVE-010").contains("SENSITIVE-010"));
    }
}

#[cfg(test)]
mod acl_tests {
    use std::fs;
    use std::path::PathBuf;

    // The exact command surface, unchanged in contract 1.6.0: the three TASK-I1.1-015
    // system commands plus the four additive DB diagnostics commands.
    const COMMANDS: [&str; 7] = [
        "system.getStatus",
        "system.getVersion",
        "system.shutdown",
        "db.getStatus",
        "db.migrate",
        "db.backup",
        "db.restore",
    ];
    // The autogenerated identifiers contain a dot, which Tauri 2.11 rejects in
    // capability references; these aliases grant the same commands only.
    const ALIASES: [&str; 7] = [
        "allow-system-get-status",
        "allow-system-get-version",
        "allow-system-shutdown",
        "allow-db-get-status",
        "allow-db-migrate",
        "allow-db-backup",
        "allow-db-restore",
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
    /// must be exactly the frozen seven (never a subset).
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
    fn capabilities_allow_only_the_seven_registered_commands() {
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
            "capabilities must grant exactly the seven command aliases"
        );
        assert!(
            permissions.iter().all(|permission| {
                !permission.contains('*') && !permission.starts_with("deny-")
            }),
            "capabilities must not grant wildcard or deny permissions"
        );
        // Genuine negative: appending an eighth alias must not compare equal to
        // the frozen allowlist (the exact-equality assertion is the guard).
        let mut widened_permissions = permissions.clone();
        widened_permissions.push("allow-db-extra".to_string());
        assert_ne!(
            widened_permissions, expected_permissions,
            "an eighth command alias must be rejected by the capability allowlist"
        );
        assert!(
            !acl_allows(&permissions, "allow-db-extra"),
            "an eighth command alias must not be granted by the capability"
        );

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
        // the same seven commands (each handler must carry its `#[command]`).
        // Normalise CRLF to LF before any fixture mutation: a Windows checkout
        // with `core.autocrlf=true` stores this file with CRLF endings, so the
        // `\n`-based patterns below must not depend on the checkout's line
        // endings (CI is LF, the default Windows worktree is CRLF).
        let lib_rs = fs::read_to_string(root.join("src/lib.rs")).expect("src/lib.rs is missing");
        let lib_rs = lib_rs.replace("\r\n", "\n");
        assert_eq!(
            registered_command_names(&lib_rs)
                .expect("generate_handler! must register exactly the seven contract commands"),
            COMMANDS,
            "the Tauri invoke_handler drifted from the frozen command surface"
        );

        // Genuine negative: registering an eighth handler *and* its command
        // attribute must be rejected, not silently accepted as a subset.
        let mut widened_handlers = lib_rs.replace(
            "            db_restore\n        ]",
            "            db_restore,\n            db_extra\n        ]",
        );
        assert_ne!(
            widened_handlers, lib_rs,
            "the negative test must actually add the eighth handler"
        );
        widened_handlers.push_str(
            "\n#[command(rename = \"db.extra\", rename_all = \"snake_case\")]\nasync fn db_extra() {}\n",
        );
        assert!(
            registered_command_names(&widened_handlers).is_err(),
            "an eighth registered command must be rejected by the invoke_handler guard"
        );
    }
}
