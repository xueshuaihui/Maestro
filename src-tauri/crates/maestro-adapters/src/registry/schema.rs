//! Discovery-table surface used by the Registry Repository.
//!
//! `REGISTRY_DDL` is a verbatim reference copy of the four discovery tables in
//! `contracts/schema.sql:10-85` (plus the `events` table shape that
//! `EventRepository` writes). It is exposed so tests can build an isolated
//! database without depending on the migration bundle; the production path
//! never executes it — migrations own DDL, the repository owns DML only.

use maestro_ports::RegistryError;
use rusqlite::Connection;

/// The complete write surface of a scan. Nothing outside this list may be
/// touched by a Registry operation (AC-02: no Employee/Session side effects).
pub const DISCOVERY_TABLES: [&str; 5] = [
    "cli_scan_runs",
    "cli_installations",
    "cli_scan_candidates",
    "agent_client_apps",
    "events",
];

/// Reference DDL for isolated tests. Keys and CHECK constraints mirror the
/// contract exactly; any drift here is a test-fixture bug, not a migration.
pub const REGISTRY_DDL: &str = "
CREATE TABLE IF NOT EXISTS cli_scan_runs (
  scan_id TEXT PRIMARY KEY,
  mode TEXT NOT NULL CHECK(mode IN ('incremental','full','manual')),
  state TEXT NOT NULL CHECK(state IN ('running','completed','partial','failed','cancelled')),
  started_at TEXT NOT NULL,
  finished_at TEXT,
  discovered_count INTEGER NOT NULL DEFAULT 0,
  updated_count INTEGER NOT NULL DEFAULT 0,
  failed_count INTEGER NOT NULL DEFAULT 0,
  summary_json TEXT NOT NULL DEFAULT '{}'
);
CREATE TABLE IF NOT EXISTS cli_installations (
  installation_id TEXT PRIMARY KEY,
  cli_kind TEXT NOT NULL,
  display_name TEXT NOT NULL,
  executable_path TEXT NOT NULL,
  normalized_version TEXT,
  version_raw TEXT,
  fingerprint TEXT NOT NULL,
  adapter_id TEXT,
  adapter_version TEXT,
  transport TEXT,
  protocol_versions_json TEXT NOT NULL DEFAULT '[]',
  capability_snapshot_json TEXT NOT NULL DEFAULT '{}',
  discovery_state TEXT NOT NULL DEFAULT 'discovered' CHECK(discovery_state IN ('discovered','missing','unsupported','duplicate')),
  health_state TEXT NOT NULL DEFAULT 'unknown' CHECK(health_state IN ('unknown','healthy','degraded','unhealthy')),
  auth_state TEXT NOT NULL DEFAULT 'unknown' CHECK(auth_state IN ('unknown','required','valid','expired','failed','not_applicable')),
  adapter_state TEXT NOT NULL DEFAULT 'unsupported' CHECK(adapter_state IN ('unsupported','available','error')),
  source TEXT NOT NULL DEFAULT 'scan',
  last_scan_id TEXT REFERENCES cli_scan_runs(scan_id),
  last_checked_at TEXT,
  last_error TEXT,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS cli_scan_candidates (
  candidate_id TEXT PRIMARY KEY,
  scan_id TEXT NOT NULL REFERENCES cli_scan_runs(scan_id) ON DELETE CASCADE,
  candidate_path TEXT NOT NULL,
  resource_kind TEXT NOT NULL DEFAULT 'cli_executable' CHECK(resource_kind IN ('cli_executable','desktop_app','ide_extension','local_endpoint','unknown')),
  source TEXT NOT NULL,
  detection_state TEXT NOT NULL,
  installation_id TEXT REFERENCES cli_installations(installation_id),
  error_code TEXT,
  error_message TEXT,
  probed_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS agent_client_apps (
  app_installation_id TEXT PRIMARY KEY,
  client_kind TEXT NOT NULL,
  display_name TEXT NOT NULL,
  resource_kind TEXT NOT NULL CHECK(resource_kind IN ('desktop_app','ide_extension','local_endpoint','developer_tool')),
  bundle_or_package_id TEXT,
  install_path TEXT,
  executable_path TEXT,
  version_raw TEXT,
  normalized_version TEXT,
  fingerprint TEXT NOT NULL,
  discovery_state TEXT NOT NULL DEFAULT 'discovered' CHECK(discovery_state IN ('discovered','missing','duplicate','unclassified')),
  adapter_state TEXT NOT NULL DEFAULT 'unsupported' CHECK(adapter_state IN ('unsupported','pending_validation','available','error')),
  capability_snapshot_json TEXT NOT NULL DEFAULT '{}',
  discovery_sources_json TEXT NOT NULL DEFAULT '[]',
  last_scan_id TEXT REFERENCES cli_scan_runs(scan_id),
  last_checked_at TEXT,
  last_error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(client_kind, fingerprint)
);
CREATE TABLE IF NOT EXISTS events (
  cursor INTEGER PRIMARY KEY AUTOINCREMENT,
  event_id TEXT NOT NULL UNIQUE,
  event_type TEXT NOT NULL,
  aggregate_type TEXT NOT NULL,
  aggregate_id TEXT NOT NULL,
  source TEXT NOT NULL,
  correlation_id TEXT,
  causation_id TEXT,
  payload_json TEXT NOT NULL,
  occurred_at TEXT NOT NULL,
  recorded_at TEXT NOT NULL
);
";

/// Fail fast when the caller handed us an unmigrated database. Read-only:
/// verifying the surface never creates a table.
pub fn require_tables(connection: &Connection) -> Result<(), RegistryError> {
    for table in DISCOVERY_TABLES {
        let exists: Option<i64> = connection
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                rusqlite::params![table],
                |row| row.get(0),
            )
            .map_err(|error| {
                RegistryError::new(
                    "DB_REGISTRY_SCHEMA_MISSING",
                    format!("check table {table}: {error}"),
                )
            })?;
        if exists.is_none() {
            return Err(RegistryError::new(
                "DB_REGISTRY_SCHEMA_MISSING",
                format!("required discovery table {table} is missing; run db.migrate first"),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_ddl_creates_every_declared_table() {
        let connection = Connection::open_in_memory().expect("open test db");
        connection.execute_batch(REGISTRY_DDL).expect("apply DDL");
        require_tables(&connection).expect("all discovery tables present");
    }
}
