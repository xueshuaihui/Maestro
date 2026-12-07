//! Real Tauri v2 desktop shell for Maestro.
//!
//! Only the two commands declared in contracts/commands.yaml are registered.
//! Build identity comes from build.rs (git HEAD, contract file, migrations,
//! build clock); no value is hardcoded in the UI.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::command;

static CORRELATION_SEQUENCE: AtomicU64 = AtomicU64::new(1);

fn correlation_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = CORRELATION_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("cid-{nanos:x}-{sequence:x}")
}

/// One-directional stdout log writer: a closed pipe must never panic the app.
fn emit_log(line: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
}

fn success_log_line(correlation_id: &str) -> String {
    format!(
        "[maestro-desktop] command=system.getStatus correlation_id={correlation_id} daemon_state=DISCONNECTED active_runs=0"
    )
}

fn probe_error_log_line(correlation_id: &str) -> String {
    format!(
        "[maestro-desktop] command=system.getStatus outcome=error reason=contract_probe_argument correlation_id={correlation_id}"
    )
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
struct CommandError {
    code: &'static str,
    message: String,
    retryable: bool,
    correlation_id: String,
}

fn contract_probe_error(correlation_id: &str) -> CommandError {
    CommandError {
        code: "IPC_INVALID_ARGUMENT",
        message: "unexpected argument diagnostic_probe for system.getStatus".to_string(),
        retryable: true,
        correlation_id: correlation_id.to_string(),
    }
}

#[derive(Debug, Clone, Serialize)]
struct BuildIdentity {
    app: &'static str,
    version: &'static str,
    build_channel: &'static str,
    commit: &'static str,
    build_id: &'static str,
    contract_version: &'static str,
    data_source: &'static str,
    mock_mode: &'static str,
}

fn build_identity() -> BuildIdentity {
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

#[derive(Debug, Clone, Serialize)]
struct SystemStatus {
    daemon_state: &'static str,
    db_state: &'static str,
    active_runs: u32,
    scan_state: &'static str,
    correlation_id: String,
    build: BuildIdentity,
}

fn status_result(diagnostic_probe: Option<String>) -> Result<SystemStatus, CommandError> {
    if let Some(correlation_id) = diagnostic_probe {
        let error = contract_probe_error(&correlation_id);
        emit_log(&probe_error_log_line(&error.correlation_id));
        return Err(error);
    }

    let correlation_id = correlation_id();
    emit_log(&success_log_line(&correlation_id));
    Ok(SystemStatus {
        // I1.1-002 does not start a Daemon or a database: these are the real
        // current states, not a simulated run.
        daemon_state: "DISCONNECTED",
        db_state: "NOT_CONFIGURED",
        active_runs: 0,
        scan_state: "NOT_RUN",
        correlation_id,
        build: build_identity(),
    })
}

// The wire argument is deliberately snake_case (`diagnostic_probe`): the
// front end, contracts/commands.yaml and this command must agree on one name.
// Tauri v2 otherwise camel-cases Rust parameter names, which silently turned
// the out-of-contract probe into a missing `Option` (None) and let the call
// succeed — the client-gate round 20261207T133942Z caught exactly that.
#[command(rename = "system.getStatus", rename_all = "snake_case")]
fn system_get_status(diagnostic_probe: Option<String>) -> Result<SystemStatus, CommandError> {
    status_result(diagnostic_probe)
}

#[command(rename = "system.getVersion")]
fn system_get_version() -> VersionInfo {
    let correlation_id = correlation_id();
    emit_log(&format!(
        "[maestro-desktop] command=system.getVersion correlation_id={correlation_id}"
    ));
    version_info()
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![system_get_status, system_get_version])
        .run(tauri::generate_context!())
        .expect("error while running Maestro Desktop Client");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_identity_is_traceable_to_the_build() {
        let identity = build_identity();
        assert_eq!(identity.app, "maestro-desktop");
        assert_eq!(identity.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(identity.commit.len(), 40);
        assert!(identity.commit.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!identity.build_id.is_empty());
        assert_eq!(identity.contract_version, "1.2.0");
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
        let error = status_result(Some(id.clone())).expect_err("probe must be rejected");
        assert_eq!(error.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(error.correlation_id, id);
        assert_eq!(error.retryable, true);
        assert!(error.message.contains("diagnostic_probe"));

        let line = probe_error_log_line(&error.correlation_id);
        assert!(line.contains(&id), "stdout log must carry the UI correlation id");
        assert!(line.contains("command=system.getStatus"));
        assert!(line.contains("outcome=error"));
        assert!(!line.to_ascii_lowercase().contains("secret"));
        assert!(!line.to_ascii_lowercase().contains("token"));
    }

    #[test]
    fn normal_status_keeps_the_verified_success_log_format() {
        let status = status_result(None).expect("normal getStatus must succeed");
        let line = success_log_line(&status.correlation_id);
        assert!(line.contains(&status.correlation_id));
        assert!(line.contains("command=system.getStatus"));
        assert!(line.contains("daemon_state=DISCONNECTED"));
        assert!(line.contains("active_runs=0"));
        assert_eq!(status.active_runs, 0);
        assert_eq!(status.daemon_state, "DISCONNECTED");
    }
}

#[cfg(test)]
mod acl_tests {
    use std::fs;
    use std::path::PathBuf;

    const COMMANDS: [&str; 2] = ["system.getStatus", "system.getVersion"];
    // The autogenerated identifiers contain a dot, which Tauri 2.11 rejects in
    // capability references; these aliases grant the same two commands only.
    const ALIASES: [&str; 2] = ["allow-system-get-status", "allow-system-get-version"];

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

    #[test]
    fn capabilities_allow_only_the_two_registered_system_commands() {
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
            "capabilities must grant exactly the two command aliases"
        );
        assert!(
            permissions.iter().all(|permission| {
                !permission.contains('*') && !permission.starts_with("deny-")
            }),
            "capabilities must not grant wildcard or deny permissions"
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
                vec![
                    format!("allow-{command}"),
                    format!("deny-{command}")
                ],
                "autogenerated identifiers drifted from the AppManifest commands"
            );
            assert_eq!(
                all_bracketed_strings(&toml, "commands.allow = [", "permission allow commands")
                    .remove(0),
                vec![command.to_owned()]
            );
        }
    }
}
