//! Real Tauri v2 desktop shell for Maestro.
//!
//! Only the two commands declared in contracts/commands.yaml are registered.
//! Build identity comes from build.rs (git HEAD, contract file, migrations,
//! build clock); no value is hardcoded in the UI.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::command;

static CORRELATION_SEQUENCE: AtomicU64 = AtomicU64::new(1);

fn correlation_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before UNIX epoch")
        .as_nanos();
    let sequence = CORRELATION_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("cid-{nanos:x}-{sequence:x}")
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

#[command(rename = "system.getStatus")]
fn system_get_status() -> SystemStatus {
    let correlation_id = correlation_id();
    println!(
        "[maestro-desktop] command=system.getStatus correlation_id={correlation_id} daemon_state=DISCONNECTED active_runs=0"
    );
    SystemStatus {
        // I1.1-002 does not start a Daemon or a database: these are the real
        // current states, not a simulated run.
        daemon_state: "DISCONNECTED",
        db_state: "NOT_CONFIGURED",
        active_runs: 0,
        scan_state: "NOT_RUN",
        correlation_id,
        build: build_identity(),
    }
}

#[command(rename = "system.getVersion")]
fn system_get_version() -> VersionInfo {
    let correlation_id = correlation_id();
    println!("[maestro-desktop] command=system.getVersion correlation_id={correlation_id}");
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
    fn correlation_id_fits_the_contract_id_constraints() {
        let id = correlation_id();
        assert!(id.len() >= 8 && id.len() <= 128, "unexpected id: {id}");
        assert!(id.starts_with("cid-"));
        assert_ne!(id, correlation_id());
    }
}
