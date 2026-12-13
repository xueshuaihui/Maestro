//! Concrete SQLite implementation of [`maestro_ports::CliRegistryRepository`].
//!
//! Every statement is parameterised and targets one of the five tables in
//! [`super::schema::DISCOVERY_TABLES`]. There is no `DELETE` statement in this
//! module: a candidate that disappears from a later scan is marked `missing`
//! and its row remains available for diagnostics (AC-01).

use maestro_infrastructure::sqlite::{Db, DbError, EventRepository, NewEvent};
use maestro_ports::{
    CandidateRecord, CliRegistryRepository, EventAppendOutcome, InstallationRecord,
    InstallationTarget, PersistSummary, RegistryError, RegistryEventRecord, ScanPersistenceBatch,
    ScanRunRecord,
};
use rusqlite::{params, Connection, Transaction};

use super::model::{merge_sources, table_for};

/// Stable prefix for registry write failures. Kept separate from the
/// infrastructure codes so a caller can tell which layer rejected the write.
const WRITE_FAILED: &str = "DB_REGISTRY_WRITE_FAILED";

/// Registry Repository over an already-open, migrated database handle.
/// The handle is borrowed so it shares the daemon's PRAGMA and lock state.
pub struct SqliteCliRegistry<'a> {
    db: &'a Db,
}

impl<'a> SqliteCliRegistry<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    fn with_connection<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, RegistryError>,
    ) -> Result<T, RegistryError> {
        self.db
            .with(|connection| Ok(f(connection)))
            .map_err(from_db_error)
            .and_then(|inner| inner)
    }

    /// Transactional variant: the closure receives exclusive access so it can
    /// open a `Transaction`, and the nested `Result` is flattened afterwards.
    fn with_transaction<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T, RegistryError>,
    ) -> Result<T, RegistryError> {
        self.db
            .with_mut(|connection| Ok(f(connection)))
            .map_err(from_db_error)
            .and_then(|inner| inner)
    }
}

fn from_db_error(error: DbError) -> RegistryError {
    RegistryError::new(error.code().as_str(), error.message().to_string())
}

fn write_error(context: &'static str, error: impl std::fmt::Display) -> RegistryError {
    RegistryError::new(WRITE_FAILED, format!("{context}: {error}"))
}

impl CliRegistryRepository for SqliteCliRegistry<'_> {
    fn save_scan_run(&self, run: &ScanRunRecord) -> Result<(), RegistryError> {
        self.with_connection(|connection| {
            // A repeated id is an idempotent replay: never reset a finished
            // run back to `running`.
            connection
                .execute(
                    "INSERT INTO cli_scan_runs \
                       (scan_id, mode, state, started_at, summary_json) \
                     VALUES (?1, ?2, ?3, ?4, ?5) \
                     ON CONFLICT(scan_id) DO NOTHING",
                    params![
                        run.scan_id,
                        run.mode,
                        run.state,
                        run.started_at,
                        run.summary_json
                    ],
                )
                .map_err(|error| write_error("insert cli_scan_runs", error))?;
            Ok(())
        })
    }

    fn finish_scan_run(&self, run: &ScanRunRecord) -> Result<(), RegistryError> {
        self.with_connection(|connection| {
            let changed = connection
                .execute(
                    "UPDATE cli_scan_runs SET state = ?1, finished_at = ?2, \
                       discovered_count = ?3, updated_count = ?4, failed_count = ?5, \
                       summary_json = ?6 WHERE scan_id = ?7",
                    params![
                        run.state,
                        run.finished_at,
                        run.discovered_count,
                        run.updated_count,
                        run.failed_count,
                        run.summary_json,
                        run.scan_id
                    ],
                )
                .map_err(|error| write_error("update cli_scan_runs", error))?;
            if changed == 0 {
                return Err(RegistryError::new(
                    WRITE_FAILED,
                    format!("scan run {} does not exist", run.scan_id),
                ));
            }
            Ok(())
        })
    }

    fn upsert_installations(
        &self,
        batch: &ScanPersistenceBatch,
    ) -> Result<PersistSummary, RegistryError> {
        self.with_transaction(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| write_error("begin installation transaction", error))?;
            let summary = upsert_installations_in(&transaction, batch)?;
            transaction
                .commit()
                .map_err(|error| write_error("commit installation transaction", error))?;
            Ok(summary)
        })
    }

    fn upsert_candidates(&self, batch: &ScanPersistenceBatch) -> Result<usize, RegistryError> {
        self.with_transaction(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| write_error("begin candidate transaction", error))?;
            let written = upsert_candidates_in(&transaction, batch)?;
            transaction
                .commit()
                .map_err(|error| write_error("commit candidate transaction", error))?;
            Ok(written)
        })
    }

    fn mark_missing(&self, scan_id: &str, at: &str) -> Result<usize, RegistryError> {
        self.with_transaction(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| write_error("begin missing transaction", error))?;
            let marked = mark_missing_in(&transaction, scan_id, at)?;
            transaction
                .commit()
                .map_err(|error| write_error("commit missing transaction", error))?;
            Ok(marked)
        })
    }

    fn append_event(
        &self,
        event: &RegistryEventRecord,
    ) -> Result<EventAppendOutcome, RegistryError> {
        let new_event = NewEvent {
            event_type: event.event_type.clone(),
            aggregate_type: event.aggregate_type.clone(),
            aggregate_id: event.aggregate_id.clone(),
            source: event.source.clone(),
            correlation_id: Some(event.correlation_id.clone()),
            causation_id: event.causation_id.clone(),
            payload_json: event.payload_json.clone(),
            occurred_at: event.occurred_at.clone(),
            recorded_at: event.recorded_at.clone(),
            canonical_preimage: event.canonical_preimage.clone(),
        };
        let record = EventRepository::new(self.db)
            .append(&new_event)
            .map_err(from_db_error)?;
        Ok(EventAppendOutcome {
            event_id: record.event_id,
            cursor: record.cursor,
            inserted: record.inserted,
        })
    }

    fn persist_scan(&self, batch: &ScanPersistenceBatch) -> Result<PersistSummary, RegistryError> {
        self.with_transaction(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| write_error("begin scan transaction", error))?;
            let mut summary = upsert_installations_in(&transaction, batch)?;
            summary.candidates = upsert_candidates_in(&transaction, batch)?;
            summary.marked_missing =
                mark_missing_in(&transaction, &batch.scan_id, &batch.checked_at)?;
            summary.duplicates = batch.duplicate_count;
            transaction
                .commit()
                .map_err(|error| write_error("commit scan transaction", error))?;
            Ok(summary)
        })
    }
}

/// UPSERT into both product tables. `ON CONFLICT DO UPDATE` is the merge
/// primitive: a deterministic id always lands on the same physical row.
fn upsert_installations_in(
    transaction: &Transaction<'_>,
    batch: &ScanPersistenceBatch,
) -> Result<PersistSummary, RegistryError> {
    let mut summary = PersistSummary::default();
    for input in &batch.installations {
        // The batch is the authority for scan_id / checked_at: a row's own
        // fields must never let one installation escape this scan's anchor.
        let row = InstallationRecord {
            scan_id: batch.scan_id.clone(),
            checked_at: batch.checked_at.clone(),
            ..input.clone()
        };
        match row.target {
            InstallationTarget::Cli => {
                upsert_cli(transaction, &row)?;
                summary.cli_installations += 1;
            }
            InstallationTarget::AgentClient => {
                upsert_agent_client(transaction, &row)?;
                summary.agent_client_installations += 1;
            }
        }
    }
    Ok(summary)
}

fn upsert_cli(transaction: &Transaction<'_>, row: &InstallationRecord) -> Result<(), RegistryError> {
    transaction
        .execute(
            "INSERT INTO cli_installations (\
               installation_id, cli_kind, display_name, executable_path, normalized_version, \
               version_raw, fingerprint, protocol_versions_json, capability_snapshot_json, \
               discovery_state, health_state, auth_state, adapter_state, source, last_scan_id, \
               last_checked_at, enabled, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, '[]', '{}', ?7, ?8, ?9, ?10, \
               'scan', ?11, ?12, 1, ?12, ?12) \
             ON CONFLICT(installation_id) DO UPDATE SET \
               display_name = excluded.display_name, \
               executable_path = excluded.executable_path, \
               version_raw = excluded.version_raw, \
               fingerprint = excluded.fingerprint, \
               discovery_state = excluded.discovery_state, \
               health_state = excluded.health_state, \
               auth_state = excluded.auth_state, \
               adapter_state = excluded.adapter_state, \
               source = excluded.source, \
               last_scan_id = excluded.last_scan_id, \
               last_checked_at = excluded.last_checked_at, \
               updated_at = excluded.updated_at",
            params![
                row.installation_id,
                row.client_kind,
                row.display_name,
                row.executable_path,
                row.version_raw,
                row.fingerprint,
                row.discovery_state,
                row.health_state.as_str(),
                row.auth_state.as_str(),
                row.adapter_state,
                row.scan_id,
                row.checked_at
            ],
        )
        .map_err(|error| write_error("upsert cli_installations", error))?;
    Ok(())
}

fn upsert_agent_client(
    transaction: &Transaction<'_>,
    row: &InstallationRecord,
) -> Result<(), RegistryError> {
    let sources = merge_sources(read_sources(transaction, row).as_deref(), &row.sources);
    transaction
        .execute(
            "INSERT INTO agent_client_apps (\
               app_installation_id, client_kind, display_name, resource_kind, \
               bundle_or_package_id, install_path, executable_path, version_raw, \
               normalized_version, fingerprint, discovery_state, adapter_state, \
               capability_snapshot_json, discovery_sources_json, last_scan_id, last_checked_at, \
               created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, ?10, ?11, '{}', ?12, ?13, ?14, \
               ?14, ?14) \
             ON CONFLICT(app_installation_id) DO UPDATE SET \
               display_name = excluded.display_name, \
               resource_kind = excluded.resource_kind, \
               bundle_or_package_id = excluded.bundle_or_package_id, \
               install_path = excluded.install_path, \
               executable_path = excluded.executable_path, \
               version_raw = excluded.version_raw, \
               fingerprint = excluded.fingerprint, \
               discovery_state = excluded.discovery_state, \
               adapter_state = excluded.adapter_state, \
               discovery_sources_json = excluded.discovery_sources_json, \
               last_scan_id = excluded.last_scan_id, \
               last_checked_at = excluded.last_checked_at, \
               updated_at = excluded.updated_at",
            params![
                row.installation_id,
                row.client_kind,
                row.display_name,
                row.resource_kind,
                row.bundle_id,
                // Preserve the 013 mapping: an agent client's observed path
                // lands in `install_path` and `executable_path` stays NULL.
                row.executable_path,
                Option::<String>::None,
                row.version_raw,
                row.fingerprint,
                row.discovery_state,
                row.adapter_state,
                sources,
                row.scan_id,
                row.checked_at
            ],
        )
        .map_err(|error| write_error("upsert agent_client_apps", error))?;
    Ok(())
}

fn read_sources(transaction: &Transaction<'_>, row: &InstallationRecord) -> Option<String> {
    transaction
        .query_row(
            &format!(
                "SELECT discovery_sources_json FROM {} WHERE app_installation_id = ?1",
                table_for(row.target)
            ),
            params![row.installation_id],
            |found| found.get(0),
        )
        .ok()
}

fn upsert_candidates_in(
    transaction: &Transaction<'_>,
    batch: &ScanPersistenceBatch,
) -> Result<usize, RegistryError> {
    let mut written = 0;
    for row in &batch.candidates {
        let candidate = CandidateRecord {
            probed_at: batch.checked_at.clone(),
            ..row.clone()
        };
        transaction
            .execute(
                "INSERT INTO cli_scan_candidates (\
                   candidate_id, scan_id, candidate_path, resource_kind, source, \
                   detection_state, installation_id, probed_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                 ON CONFLICT(candidate_id) DO NOTHING",
                params![
                    candidate.candidate_id,
                    candidate.scan_id,
                    candidate.candidate_path,
                    candidate.resource_kind,
                    candidate.source,
                    candidate.detection_state,
                    candidate.installation_id,
                    candidate.probed_at
                ],
            )
            .map_err(|error| write_error("insert cli_scan_candidates", error))?;
        written += 1;
    }
    Ok(written)
}

/// Reconciliation: installations last seen by an older scan become `missing`.
/// There is intentionally no DELETE — a historical missing row survives every
/// later scan (AC-01). Reappearing candidates are restored to `discovered` by
/// the UPSERT above, which also refreshes `last_scan_id`.
fn mark_missing_in(
    transaction: &Transaction<'_>,
    scan_id: &str,
    at: &str,
) -> Result<usize, RegistryError> {
    let mut marked = 0;
    for table in ["cli_installations", "agent_client_apps"] {
        marked += transaction
            .execute(
                &format!(
                    "UPDATE {table} SET discovery_state = 'missing', \
                       last_checked_at = ?1, updated_at = ?1 \
                     WHERE last_scan_id IS NOT NULL AND last_scan_id <> ?2 \
                       AND discovery_state <> 'missing'"
                ),
                params![at, scan_id],
            )
            .map_err(|error| write_error("mark installations missing", error))?;
    }
    Ok(marked)
}
