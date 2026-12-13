//! Discovery runtime (TASK-I1.1-013, WP-03).
//!
//! Connects the real providers to the four product tables that already exist in
//! `contracts/schema.sql:10-85` — **no new migration, no DDL change** — and to
//! the three `cli.scan.*` events declared in `contracts/events.yaml:49-57`.
//!
//! Three shapes are reused rather than invented:
//!
//! * idempotency: the `command_idempotency` key shape and the
//!   `begin_persistent` / `finish_persistent` helpers of TASK-I1.1-005's
//!   `db.rs` (`cli.scan` is `idempotency_required: true`);
//! * events: TASK-I1.1-006's `EventRepository` and the deterministic
//!   five-tuple `event_id` preimage, so a repeated provider row is recognised
//!   as a duplicate instead of being written twice;
//! * routing: one `cli.scan.progress` per provider whose `state` carries the
//!   provider identity (`provider.apps.macos=scanned`). Without that, two
//!   providers would share a state and the second event would be silently
//!   deduplicated by `events.event_id UNIQUE`.
//!
//! Nothing here invents a field: every response is mapped onto the declared
//! `$defs` (`CliScanResult`, `CliListResult`, `AgentClientInstallation`) and
//! every `additionalProperties: false` shape is emitted with declared keys only.

use std::path::PathBuf;

use maestro_adapters::registry::SqliteCliRegistry;
use maestro_application::discovery::{policy, Classification, DiscoveryScope, InstallationTable};
use maestro_application::events as rule;
use maestro_infrastructure::sqlite::{Db, DbConfig, DbError, DbErrorCode};
use maestro_ports::{
    installation_id_for, CandidateRecord, CliRegistryRepository, InstallationRecord,
    InstallationTarget, PersistSummary, RegistryAuthState, RegistryEventRecord,
    RegistryHealthState, ScanPersistenceBatch, ScanRunRecord,
};
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, replay_error, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED, STATE_FAILED,
    STATE_PROCESSING,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

/// Stable code for an idempotency-key reuse with a different body.
pub const IDEMPOTENCY_CONFLICT: &str = "IDEMPOTENCY_CONFLICT";

/// Rows one `cli.list` / `agentClient.list` read may return.
pub const LIST_LIMIT: i64 = 200;
/// Contract maximum of `AgentClientListRequest.limit`.
pub const LIST_LIMIT_MAX: i64 = 500;

const EVENT_SOURCE: &str = "maestro-daemon";
const SCAN_EVENT_STARTED: &str = "cli.scan.started";
const SCAN_EVENT_PROGRESS: &str = "cli.scan.progress";
const SCAN_EVENT_COMPLETED: &str = "cli.scan.completed";
const SCAN_AGGREGATE_TYPE: &str = "cli_scan_run";

/// Discovery command access for one daemon instance.
pub struct DiscoveryRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl DiscoveryRuntime {
    pub fn new(db_path: PathBuf, instance_id: String) -> Self {
        Self {
            db_path,
            instance_id,
        }
    }

    /// The live handle, or `None` when the database is absent or not migrated.
    /// Never creates the file: discovery appears with the first migration.
    fn open(&self) -> Option<Db> {
        if !self.db_path.exists() {
            return None;
        }
        let db = Db::open(&DbConfig::new(self.db_path.clone())).ok()?;
        db.schema_version().ok().flatten()?;
        Some(db)
    }

    /// `cli.scan`.
    pub fn scan(
        &self,
        correlation_id: &str,
        mode: &str,
        include_paths: &[String],
        idempotency_key: &str,
    ) -> Result<Value, DbCommandError> {
        let Some(db) = self.open() else {
            return Err(unavailable(correlation_id));
        };
        let scope_key = target_scope_for_path(&self.db_path);
        let key = scoped_idempotency_key("cli.scan", &scope_key, idempotency_key);
        let mut roots: Vec<String> = include_paths
            .iter()
            .map(|root| root.trim().to_string())
            .filter(|root| !root.is_empty())
            .collect();
        roots.sort();
        let hash = request_hash(json!({ "mode": mode, "include_paths": roots }));

        // --- idempotent replay / conflict, using 005's own row shape ---
        match read_idempotency_row(&db, &key) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    log(&format!(
                        "[maestro-daemon] command=cli.scan outcome=conflict code={IDEMPOTENCY_CONFLICT} correlation_id={correlation_id}"
                    ));
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different cli.scan request",
                        false,
                        correlation_id,
                    ));
                }
                match row.state.as_str() {
                    STATE_COMPLETED => {
                        if let Some(response) = row.response_json {
                            // `CliScanResult` is `additionalProperties: false`, so
                            // no "replayed" marker may be added: the replay is
                            // recognised by the *same* `scan_id`, the same
                            // counters and the absence of a second run row.
                            let value: Value =
                                serde_json::from_str(&response).map_err(|error| {
                                    DbCommandError::new(
                                        "IPC_ERROR",
                                        format!("stored cli.scan result is unreadable: {error}"),
                                        true,
                                        correlation_id,
                                    )
                                })?;
                            log(&format!(
                                "[maestro-daemon] command=cli.scan outcome=idempotent_replay correlation_id={correlation_id} scan_id={}",
                                value.get("scan_id").and_then(Value::as_str).unwrap_or("-")
                            ));
                            return Ok(value);
                        }
                    }
                    STATE_FAILED => {
                        // A failed scan replays as the same failure, never as a
                        // success-shaped result object.
                        if let Some(response) = row.response_json {
                            if let Some(error) = replay_error(&response, correlation_id) {
                                log(&format!(
                                    "[maestro-daemon] command=cli.scan outcome=idempotent_replay code={} correlation_id={correlation_id}",
                                    error.code
                                ));
                                return Err(error);
                            }
                        }
                    }
                    STATE_PROCESSING if !row.is_stale(now_ms()) => {
                        return Err(DbCommandError::conflict(
                            "the same idempotency_key is still processing",
                            true,
                            correlation_id,
                        ));
                    }
                    _ => {}
                }
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }

        if let Err(error) = begin_persistent(&db, &key, "cli.scan", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let scan_id = format!("scan-{:016x}", now_ms() ^ random_salt(&self.instance_id));
        let started_at = rfc3339_from_ms(now_ms());
        let scope = DiscoveryScope::with_extra_roots(roots.clone());
        // TASK-I1.1-007: the 013 pipeline plus the additive probe stage. The
        // 013 counters are untouched by the probe stage; only the existing
        // `health_state` column of `cli_installations` gets real values now.
        let report = maestro_daemon::discovery::scan_with_probe(
            &scope,
            maestro_daemon::discovery::DEFAULT_PROBE_TIMEOUT,
        );

        if let Err(error) = self.insert_run(&db, &scan_id, mode, &started_at) {
            return Err(self.fail(
                &db,
                &key,
                &hash,
                correlation_id,
                DbCommandError::from_db(error, correlation_id),
            ));
        }

        // 1. one `cli.scan.started`
        self.append_event(
            &db,
            correlation_id,
            SCAN_EVENT_STARTED,
            &scan_id,
            None,
            "started",
            json!({ "scan_id": scan_id, "mode": mode }),
            &started_at,
        );

        let persisted = match self.persist_report(&db, &scan_id, &started_at, &report) {
            Ok(persisted) => persisted,
            Err(error) => {
                return Err(self.fail(
                    &db,
                    &key,
                    &hash,
                    correlation_id,
                    DbCommandError::from_db(error, correlation_id),
                ))
            }
        };

        // 2. one `cli.scan.progress` per provider (state carries the provider id)
        for outcome in &report.outcomes {
            let state = outcome.progress_state();
            let path = policy::progress_path(&outcome.roots);
            self.append_event(
                &db,
                correlation_id,
                SCAN_EVENT_PROGRESS,
                &scan_id,
                Some("started"),
                &state,
                json!({ "scan_id": scan_id, "candidate_path": path, "state": state }),
                &started_at,
            );
        }

        let finished_at = rfc3339_from_ms(now_ms());
        let state = report.scan_state().token();
        let failures: Vec<Value> = report
            .failures()
            .into_iter()
            .map(|(outcome, message)| {
                json!({
                    "provider_id": outcome.provider_id,
                    "error_code": outcome
                        .error_code
                        .map(|code| code.as_str())
                        .unwrap_or("PROVIDER_IO_ERROR"),
                    "message": message,
                })
            })
            .collect();
        let discovered_count = persisted.discovered_count;
        let failed_count = failures.len();

        // 3. one `cli.scan.completed`
        self.append_event(
            &db,
            correlation_id,
            SCAN_EVENT_COMPLETED,
            &scan_id,
            Some("progress"),
            state,
            json!({
                "scan_id": scan_id,
                "discovered_count": discovered_count,
                "failed_count": failed_count,
            }),
            &finished_at,
        );

        if let Err(error) =
            self.finish_run(&db, &scan_id, state, &finished_at, &persisted, failed_count)
        {
            return Err(self.fail(
                &db,
                &key,
                &hash,
                correlation_id,
                DbCommandError::from_db(error, correlation_id),
            ));
        }

        let result = json!({
            "scan_id": scan_id,
            "state": state,
            "cli_discovered_count": persisted.cli_discovered,
            "agent_client_discovered_count": persisted.agent_client_discovered,
            "unclassified_candidate_count": persisted.unclassified,
            "provider_failures": failures,
        });

        if let Err(error) = finish_persistent(
            &db,
            &key,
            "cli.scan",
            &hash,
            &serde_json::to_string(&result).unwrap_or_default(),
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        log(&format!(
            "[maestro-daemon] command=cli.scan outcome=ok correlation_id={correlation_id} scan_id={} state={} cli={} agent_client={} unclassified={} providers_failed={}",
            result.get("scan_id").and_then(Value::as_str).unwrap_or("-"),
            state,
            persisted.cli_discovered,
            persisted.agent_client_discovered,
            persisted.unclassified,
            failed_count
        ));
        Ok(result)
    }

    /// `cli.list` — a bounded read of `cli_installations`.
    pub fn list_cli(
        &self,
        correlation_id: &str,
        health_state: Option<&str>,
        enabled_only: bool,
    ) -> Result<Value, DbCommandError> {
        let Some(db) = self.open() else {
            return Err(unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let sql = "SELECT installation_id, cli_kind, display_name, executable_path, \
                           fingerprint, health_state, auth_state, adapter_state, \
                           protocol_versions_json, capability_snapshot_json, enabled \
                           FROM cli_installations \
                           WHERE (?1 IS NULL OR health_state = ?1) AND (?2 = 0 OR enabled = 1) \
                           ORDER BY cli_kind, installation_id LIMIT ?3";
                let mut statement = connection.prepare(sql).map_err(|error| {
                    maestro_infrastructure::sqlite::DbError::sqlite(
                        maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                        "prepare cli.list",
                        error,
                    )
                })?;
                let rows = statement
                    .query_map(
                        rusqlite::params![
                            health_state,
                            i64::from(i32::from(enabled_only)),
                            LIST_LIMIT
                        ],
                        |row| {
                            Ok(json!({
                                "installation_id": row.get::<_, String>(0)?,
                                "cli_kind": row.get::<_, String>(1)?,
                                "display_name": row.get::<_, String>(2)?,
                                "executable_path": row.get::<_, String>(3)?,
                                "fingerprint": row.get::<_, String>(4)?,
                                "health_state": row.get::<_, String>(5)?,
                                "auth_state": row.get::<_, String>(6)?,
                                "adapter_state": row.get::<_, String>(7)?,
                                "protocol_versions": parse_string_array(&row.get::<_, String>(8)?),
                                "capabilities": parse_object(&row.get::<_, String>(9)?),
                                "enabled": row.get::<_, i64>(10)? != 0,
                            }))
                        },
                    )
                    .map_err(|error| {
                        maestro_infrastructure::sqlite::DbError::sqlite(
                            maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                            "query cli.list",
                            error,
                        )
                    })?;
                let mut items = Vec::new();
                for row in rows {
                    items.push(row.map_err(|error| {
                        maestro_infrastructure::sqlite::DbError::sqlite(
                            maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                            "read cli.list row",
                            error,
                        )
                    })?);
                }
                Ok(items)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        log(&format!(
            "[maestro-daemon] command=cli.list outcome=ok correlation_id={correlation_id} items={}",
            items.len()
        ));
        Ok(json!({ "items": items }))
    }

    /// `agentClient.list` — a bounded read of `agent_client_apps`.
    pub fn list_agents(
        &self,
        correlation_id: &str,
        resource_kind: Option<&str>,
        adapter_state: Option<&str>,
        include_missing: bool,
        limit: Option<i64>,
    ) -> Result<Value, DbCommandError> {
        let Some(db) = self.open() else {
            return Err(unavailable(correlation_id));
        };
        let limit = limit.unwrap_or(LIST_LIMIT).clamp(1, LIST_LIMIT_MAX);
        let (items, total) = db
            .with(|connection| {
                let filter = "WHERE (?1 IS NULL OR resource_kind = ?1) \
                              AND (?2 IS NULL OR adapter_state = ?2) \
                              AND (?3 = 1 OR discovery_state <> 'missing')";
                let sql = format!(
                    "SELECT app_installation_id, client_kind, display_name, resource_kind, \
                     bundle_or_package_id, install_path, executable_path, version_raw, \
                     normalized_version, fingerprint, discovery_state, adapter_state, \
                     capability_snapshot_json, discovery_sources_json FROM agent_client_apps \
                     {filter} ORDER BY client_kind, app_installation_id LIMIT ?4"
                );
                let mut statement = connection.prepare(&sql).map_err(|error| {
                    maestro_infrastructure::sqlite::DbError::sqlite(
                        maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                        "prepare agentClient.list",
                        error,
                    )
                })?;
                let rows = statement
                    .query_map(
                        rusqlite::params![
                            resource_kind,
                            adapter_state,
                            i64::from(i32::from(include_missing)),
                            limit
                        ],
                        |row| {
                            Ok(json!({
                                "app_installation_id": row.get::<_, String>(0)?,
                                "client_kind": row.get::<_, String>(1)?,
                                "display_name": row.get::<_, String>(2)?,
                                "resource_kind": row.get::<_, String>(3)?,
                                "bundle_or_package_id": row.get::<_, Option<String>>(4)?,
                                "install_path": row.get::<_, Option<String>>(5)?,
                                "executable_path": row.get::<_, Option<String>>(6)?,
                                "version_raw": row.get::<_, Option<String>>(7)?,
                                "normalized_version": row.get::<_, Option<String>>(8)?,
                                "fingerprint": row.get::<_, String>(9)?,
                                "discovery_state": row.get::<_, String>(10)?,
                                "adapter_state": row.get::<_, String>(11)?,
                                "capability_snapshot": parse_object(&row.get::<_, String>(12)?),
                                "discovery_sources": parse_string_array(&row.get::<_, String>(13)?),
                            }))
                        },
                    )
                    .map_err(|error| {
                        maestro_infrastructure::sqlite::DbError::sqlite(
                            maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                            "query agentClient.list",
                            error,
                        )
                    })?;
                let mut items = Vec::new();
                for row in rows {
                    items.push(row.map_err(|error| {
                        maestro_infrastructure::sqlite::DbError::sqlite(
                            maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                            "read agentClient.list row",
                            error,
                        )
                    })?);
                }
                let count_sql = format!("SELECT count(*) FROM agent_client_apps {filter}");
                let total: i64 = connection
                    .query_row(
                        &count_sql,
                        rusqlite::params![
                            resource_kind,
                            adapter_state,
                            i64::from(i32::from(include_missing))
                        ],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        maestro_infrastructure::sqlite::DbError::sqlite(
                            maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                            "count agentClient.list",
                            error,
                        )
                    })?;
                Ok((items, total))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        log(&format!(
            "[maestro-daemon] command=agentClient.list outcome=ok correlation_id={correlation_id} items={} total={total}",
            items.len()
        ));
        Ok(json!({ "items": items, "total": total }))
    }
}

/// The counters one persisted scan produced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PersistedCounts {
    pub cli_discovered: usize,
    pub agent_client_discovered: usize,
    pub unclassified: usize,
    pub duplicates: usize,
    pub discovered_count: usize,
}

/// Discovery never creates the database: `cli.scan` / `cli.list` /
/// `agentClient.list` need the migration that already exists, so an absent or
/// unmigrated file is reported with the declared command-layer code
/// `DB_OPEN_FAILED` (contract 1.6.0 lists it; no new code is invented).
fn unavailable(correlation_id: &str) -> DbCommandError {
    DbCommandError::new(
        "DB_OPEN_FAILED",
        "discovery requires a migrated database; run db.migrate first",
        true,
        correlation_id,
    )
}

fn random_salt(instance_id: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in instance_id.as_bytes().iter().chain(b"cli.scan") {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn parse_string_array(text: &str) -> Value {
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_array)
        .unwrap_or_else(|| json!([]))
}

fn parse_object(text: &str) -> Value {
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

fn log(line: &str) {
    let line = maestro_daemon::supervisor::sanitize_log_line(line);
    println!("{line}");
}

/// The Registry Repository carries its own stable code. The daemon command
/// layer only reports existing 005/006 codes, so fold the registry code into
/// the message instead of inventing a new contract surface.
fn registry_error_to_db(error: maestro_ports::RegistryError) -> DbError {
    DbError::new(
        DbErrorCode::EventAppendFailed,
        format!("{}: {}", error.code, error.message),
    )
}

impl DiscoveryRuntime {
    fn insert_run(
        &self,
        db: &Db,
        scan_id: &str,
        mode: &str,
        started_at: &str,
    ) -> Result<(), maestro_infrastructure::sqlite::DbError> {
        let run = ScanRunRecord::running(scan_id, mode, started_at);
        SqliteCliRegistry::new(db)
            .save_scan_run(&run)
            .map_err(registry_error_to_db)
    }

    fn finish_run(
        &self,
        db: &Db,
        scan_id: &str,
        state: &str,
        finished_at: &str,
        counts: &PersistedCounts,
        failed: usize,
    ) -> Result<(), maestro_infrastructure::sqlite::DbError> {
        let run = ScanRunRecord {
            scan_id: scan_id.to_string(),
            mode: String::new(),
            state: state.to_string(),
            started_at: String::new(),
            finished_at: Some(finished_at.to_string()),
            discovered_count: counts.discovered_count as i64,
            updated_count: counts.duplicates as i64,
            failed_count: failed as i64,
            summary_json: json!({
                "discovered_count": counts.discovered_count,
                "cli_discovered_count": counts.cli_discovered,
                "agent_client_discovered_count": counts.agent_client_discovered,
                "unclassified_candidate_count": counts.unclassified,
                "duplicate_candidate_count": counts.duplicates,
                "provider_failure_count": failed,
            })
            .to_string(),
        };
        SqliteCliRegistry::new(db)
            .finish_scan_run(&run)
            .map_err(registry_error_to_db)
    }

    /// Assemble one [`ScanPersistenceBatch`] from the discovery report and hand
    /// it to the 008 Registry Repository. All SQL (deterministic-id UPSERT,
    /// missing reconciliation, candidate insert) now lives in `maestro-adapters`;
    /// this layer only maps the 013/007 domain types onto the port records.
    fn persist_report(
        &self,
        db: &Db,
        scan_id: &str,
        at: &str,
        report: &maestro_daemon::discovery::DiscoveryReport,
    ) -> Result<PersistedCounts, maestro_infrastructure::sqlite::DbError> {
        let health: std::collections::HashMap<&str, RegistryHealthState> = report
            .probe_health
            .iter()
            .map(|row| {
                let state = match row.health {
                    maestro_daemon::discovery::HealthState::Healthy => RegistryHealthState::Healthy,
                    maestro_daemon::discovery::HealthState::Degraded => RegistryHealthState::Degraded,
                    maestro_daemon::discovery::HealthState::Unhealthy => {
                        RegistryHealthState::Unhealthy
                    }
                };
                (row.fingerprint.as_str(), state)
            })
            .collect();
        let probed = health.len();
        let (healthy, degraded, unhealthy) = report.probe_health.iter().fold(
            (0usize, 0usize, 0usize),
            |(healthy, degraded, unhealthy), row| match row.health {
                maestro_daemon::discovery::HealthState::Healthy => {
                    (healthy + 1, degraded, unhealthy)
                }
                maestro_daemon::discovery::HealthState::Degraded => {
                    (healthy, degraded + 1, unhealthy)
                }
                maestro_daemon::discovery::HealthState::Unhealthy => {
                    (healthy, degraded, unhealthy + 1)
                }
            },
        );
        log(&format!(
            "[maestro-daemon] command=cli.scan probe_stage=ok probed={probed} healthy={healthy} degraded={degraded} unhealthy={unhealthy}"
        ));

        let mut batch = ScanPersistenceBatch {
            scan_id: scan_id.to_string(),
            checked_at: at.to_string(),
            ..Default::default()
        };
        let mut unclassified = 0usize;
        for (index, entry) in report.batch.entries.iter().enumerate() {
            let target = match entry.installation_table() {
                InstallationTable::Cli => Some(InstallationTarget::Cli),
                InstallationTable::AgentClient => Some(InstallationTarget::AgentClient),
                InstallationTable::None => {
                    batch.duplicate_count += 1;
                    None
                }
            };
            if let Some(target) = target {
                let health_state = health
                    .get(entry.fingerprint.as_str())
                    .copied()
                    .unwrap_or(RegistryHealthState::Unknown);
                batch.installations.push(installation_record(
                    entry, health_state, target, scan_id, at,
                ));
                if target == InstallationTarget::AgentClient
                    && entry.discovery_state.token() == "unclassified"
                {
                    unclassified += 1;
                }
            }

            // `cli_scan_candidates.installation_id` has a foreign key onto
            // `cli_installations`, so only a CLI row may carry it.
            let source = entry
                .sources()
                .first()
                .cloned()
                .unwrap_or_else(|| "unknown".to_string());
            let mut candidate =
                CandidateRecord::new(scan_id, index, entry.candidate.path.as_str());
            candidate.resource_kind = entry.candidate_resource_kind().to_string();
            candidate.source = source;
            candidate.detection_state = entry.detection_state().to_string();
            if target == Some(InstallationTarget::Cli) {
                candidate.installation_id = Some(installation_id_for(
                    InstallationTarget::Cli,
                    &entry.fingerprint,
                ));
            }
            batch.candidates.push(candidate);
        }

        let summary: PersistSummary = SqliteCliRegistry::new(db)
            .persist_scan(&batch)
            .map_err(registry_error_to_db)?;
        // `unclassified` is counted inside `agent_client_discovered`, so the
        // total must not add it again.
        let mut counts = PersistedCounts {
            cli_discovered: summary.cli_installations,
            agent_client_discovered: summary.agent_client_installations,
            unclassified,
            duplicates: summary.duplicates,
            ..Default::default()
        };
        counts.discovered_count = counts.cli_discovered + counts.agent_client_discovered;
        Ok(counts)
    }

    #[allow(clippy::too_many_arguments)]
    fn append_event(
        &self,
        db: &Db,
        correlation_id: &str,
        event_type: &str,
        scan_id: &str,
        previous_state: Option<&str>,
        state: &str,
        payload: Value,
        at: &str,
    ) {
        // The Registry adapter reuses infrastructure's EventRepository, so
        // the deterministic event_id / cursor policy is unchanged. The
        // correlation_id is carried on every row and can be joined back to
        // the scan's persisted installations and candidates.
        let event = RegistryEventRecord {
            event_type: event_type.to_string(),
            aggregate_type: SCAN_AGGREGATE_TYPE.to_string(),
            aggregate_id: scan_id.to_string(),
            source: EVENT_SOURCE.to_string(),
            correlation_id: correlation_id.to_string(),
            causation_id: Some(maestro_daemon::supervisor::causation_id_or_placeholder(
                correlation_id,
                maestro_daemon::supervisor::causation_stage::EVENT,
            )),
            payload_json: payload.to_string(),
            occurred_at: at.to_string(),
            recorded_at: at.to_string(),
            canonical_preimage: rule::canonical_preimage(
                event_type,
                SCAN_AGGREGATE_TYPE,
                scan_id,
                previous_state,
                state,
            ),
        };
        // No outbox row: `cli.scan.*` has no registered delivery action, so an
        // enqueue would only produce `dispatch_unknown` noise on every tick.
        match SqliteCliRegistry::new(db).append_event(&event) {
            Ok(record) => log(&format!(
                "[maestro-daemon] event={event_type} outcome={} event_id={} cursor={} aggregate_id={scan_id} correlation_id={correlation_id}",
                rule::AppendOutcome::from_inserted(record.inserted).as_str(),
                record.event_id,
                record.cursor
            )),
            Err(error) => log(&format!(
                "[maestro-daemon] event={event_type} outcome=error code={} correlation_id={correlation_id}",
                error.code
            )),
        }
    }

    fn fail(
        &self,
        db: &Db,
        key: &str,
        hash: &str,
        _correlation_id: &str,
        error: DbCommandError,
    ) -> DbCommandError {
        let stored = json!({
            "code": error.code,
            "message": error.message,
            "retryable": error.retryable,
        })
        .to_string();
        let _ = finish_persistent(db, key, "cli.scan", hash, &stored, STATE_FAILED);
        log(&format!(
            "[maestro-daemon] command=cli.scan outcome=error code={} correlation_id={}",
            error.code, error.correlation_id
        ));
        error
    }
}

/// Map one 013 classification + its 007 health token onto a port record.
/// Every field is copied from a declared domain type; nothing is invented.
fn installation_record(
    entry: &Classification,
    health_state: RegistryHealthState,
    target: InstallationTarget,
    scan_id: &str,
    at: &str,
) -> InstallationRecord {
    InstallationRecord {
        installation_id: installation_id_for(target, &entry.fingerprint),
        target,
        client_kind: entry.client_kind.clone(),
        display_name: entry.display_name.clone(),
        executable_path: entry.candidate.path.clone(),
        bundle_id: entry.candidate.bundle_id.clone(),
        version_raw: entry.candidate.version_raw.clone(),
        fingerprint: entry.fingerprint.clone(),
        resource_kind: entry.resource_kind.token().to_string(),
        // A CLI row is always a fresh discovery; agent clients may be
        // `unclassified` and keep that state from the 013 classifier.
        discovery_state: match target {
            InstallationTarget::Cli => "discovered".to_string(),
            InstallationTarget::AgentClient => entry.discovery_state.token().to_string(),
        },
        adapter_state: entry.adapter_state.token().to_string(),
        health_state,
        auth_state: RegistryAuthState::Unknown,
        sources: entry.sources(),
        scan_id: scan_id.to_string(),
        checked_at: at.to_string(),
    }
}
