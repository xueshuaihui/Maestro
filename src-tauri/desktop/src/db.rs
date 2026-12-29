//! Real DB runtime owned by the daemon (TASK-I1.1-016, WP-B/WP-D).
//!
//! Every operation in this module calls the **real** SQLite execution layer from
//! TASK-I1.1-005 (`maestro-infrastructure`): `Db`, `DbConfig`, `MigrationRunner`,
//! `BackupStore`, `BackupId` and `RestoreOutcome`. There is no stub, no in-memory
//! SQLite and no hardcoded database state; a state that cannot be observed by a
//! real probe is reported as `ERROR`, never guessed.
//!
//! Layout (all under the per-user app local data directory, next to 015's
//! `runtime/`; nothing here adds a process, port, service or bundle resource):
//!
//! ```text
//! <app data>/maestro.db
//! <app data>/backups/
//! <app data>/migrations/            # written from include_str! bytes on first use
//! <app data>/diagnostics/failure-injection.db
//! <app data>/diagnostics/migrations/0001_initial.sql   # deliberately broken
//! ```
//!
//! `system.getStatus` and `db.getStatus` derive `db_state` from the real files:
//! `NOT_INITIALIZED` / `READY` / `MIGRATION_REQUIRED` / `UNSTARTABLE` / `ERROR`.
//! A state that cannot be observed is reported as `ERROR` everywhere — including
//! `src-tauri/desktop/src/client.rs`, which reports `ERROR` when no live probe
//! is possible (`NOT_CONFIGURED` no longer exists in the crate).
//!
//! Known, accepted idempotency limitation (SEC-01, out of this task's fix
//! scope): `command_idempotency` lives inside the database that `db.restore`
//! replaces, and a `processing` row is written before the operation, so a
//! snapshot can embed an in-flight row and a pre-restore key can be executed
//! again after a restore. Reusing the 005 table is a frozen decision; moving or
//! re-seeding the ledger is a registered follow-up, not silent behaviour.
//!
//! Idempotency (WP-D) reuses `contracts/schema.sql`'s `command_idempotency`
//! table. The table's primary key is a single global `idempotency_key`, so the
//! stored key is namespaced as `{method}|{target_scope}|{client_key}`:
//!
//! * `target_scope` is the first 16 hex chars of SHA-256 over the canonical
//!   database path for `db.migrate` / `db.backup`, and the `backup_id` for
//!   `db.restore`;
//! * `request_hash` is SHA-256 over the canonical JSON of the params with
//!   `idempotency_key` removed.
//!
//! Same key + same hash replays the recorded result with `replayed: true`; same
//! key + different hash is `IDEMPOTENCY_CONFLICT`. Before the first migration the
//! table does not exist (005's `has_user_tables()` fresh-database detection must
//! not be defeated by pre-creating it), so idempotency is process-local and
//! explicitly reported as `session_only`; after the first successful migration it
//! automatically becomes persistent.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use maestro_infrastructure::sqlite::{
    latest_published_version, load_migrations, BackupId, BackupStore, Db, DbConfig, DbError,
    DbErrorCode, MigrationRunner,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::runtime::{now_ms, rfc3339_from_ms};

/// The six published migrations, embedded as the exact repository bytes.
///
/// The bytes are written to `<app data>/migrations/` on first use and then
/// verified by 005's checksum ledger. `tauri.conf.json` is deliberately not
/// touched: bundle-resource changes would drag 002/015 packaging into scope.
const PUBLISHED_MIGRATION_FILES: [(&str, &str); 8] = [
    (
        "0001_initial.sql",
        include_str!("../../../migrations/0001_initial.sql"),
    ),
    (
        "0002_v1_1_to_v1_2.sql",
        include_str!("../../../migrations/0002_v1_1_to_v1_2.sql"),
    ),
    (
        "0003_v1_2_to_v1_3.sql",
        include_str!("../../../migrations/0003_v1_2_to_v1_3.sql"),
    ),
    (
        "0004_v1_3_to_v1_4.sql",
        include_str!("../../../migrations/0004_v1_3_to_v1_4.sql"),
    ),
    (
        "0005_v1_4_to_v1_5.sql",
        include_str!("../../../migrations/0005_v1_4_to_v1_5.sql"),
    ),
    (
        "0006_v1_5_to_v1_6.sql",
        include_str!("../../../migrations/0006_v1_5_to_v1_6.sql"),
    ),
    (
        "0007_v1_6_to_v1_7.sql",
        include_str!("../../../migrations/0007_v1_6_to_v1_7.sql"),
    ),
    (
        "0008_v1_7_to_v1_8.sql",
        include_str!("../../../migrations/0008_v1_7_to_v1_8.sql"),
    ),
];

/// The single fixed failure-injection migration. It is real SQL that a real
/// `MigrationRunner` executes and that really fails with a syntax error.
const INJECTION_MIGRATION_FILE: &str = "0001_initial.sql";
const INJECTION_FAILURE_KIND: &str = "syntax_error";
const INJECTION_SQL: &str = "-- TASK-I1.1-016 diagnostics failure injection: this migration is intentionally invalid.\nCREATE TABLE failure_injection_probe (id INTEGER PRIMARY KEY;\n";

/// A `processing` row older than this is considered crashed, not in progress.
pub(crate) const IDEMPOTENCY_IN_PROGRESS_TTL_MS: u64 = 10 * 60 * 1000;

/// State tokens that mirror `contracts/schema.sql`'s `command_idempotency.state`.
pub(crate) const STATE_PROCESSING: &str = "processing";
pub(crate) const STATE_COMPLETED: &str = "completed";
pub(crate) const STATE_FAILED: &str = "failed";

const READY: &str = "READY";
const NOT_INITIALIZED: &str = "NOT_INITIALIZED";
const MIGRATION_REQUIRED: &str = "MIGRATION_REQUIRED";
const UNSTARTABLE: &str = "UNSTARTABLE";
const ERROR: &str = "ERROR";

/// Authoritative built-in job definitions, embedded exactly like the SQL
/// migrations so the desktop binary has no runtime dependency on file paths.
const BUILTIN_JOBS_JSON: &str = include_str!("../../../data/builtin-jobs/v1.0.0.json");

/// Authoritative built-in workflow definitions (S2-I), embedded exactly like
/// the migrations and the built-in jobs so the binary has no runtime path
/// dependency. Seeded into the existing workflow tables after `0006`.
const BUILTIN_WORKFLOWS_JSON: &str = include_str!("../../../data/builtin-workflows/v1.0.0.json");

/// One of the 10 built-in jobs: 7 verbatim sections from the definition manual.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BuiltinJob {
    job_key: String,
    name: String,
    definition: String,
    responsibility: String,
    capability_requirements: String,
    core_skills: String,
    prompt: String,
    execution_rules: String,
    skill_catalog: String,
}

fn builtin_role_id(job_key: &str) -> String {
    format!("builtin:{job_key}")
}

fn builtin_role_version_id(job_key: &str, version_no: i64) -> String {
    format!("builtin:{job_key}:v{version_no}")
}

/// Wrap bullet lines as a JSON array of item strings, keeping the original text.
fn json_array_from_lines(text: &str) -> String {
    let items: Vec<String> = text
        .lines()
        .map(|line| line.trim())
        .map(|line| line.strip_prefix("- ").unwrap_or(line).trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
}

/// Wrap a delimiter-separated skill list as a JSON array of item strings.
fn json_array_from_delimited(text: &str, delimiter: char) -> String {
    let items: Vec<String> = text
        .split(delimiter)
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
}

/// One applied migration, as reported by the real ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbMigrationInfo {
    pub version: u32,
    pub file_name: String,
    pub checksum: String,
}

/// One migration that this database does not need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbWaivedInfo {
    pub version: u32,
    pub file_name: String,
    pub reason: String,
}

/// One restorable snapshot. `bytes`/`sha256` are the snapshot file's own values
/// from 005's metadata, never recomputed or estimated here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbBackupInfo {
    pub backup_id: String,
    pub schema_version: Option<String>,
    pub created_at: String,
    pub bytes: u64,
    pub sha256: String,
}

/// Failure-injection scratch database status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbInjectionStatus {
    pub target_database: String,
    pub migration_file: String,
    pub failure_kind: String,
    pub db_state: String,
    pub last_error_code: Option<String>,
    pub unstartable: bool,
    pub unstartable_marker: Option<String>,
}

/// `ipc.schema.json#/$defs/DbGetStatusResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbStatusResult {
    pub db_state: String,
    pub schema_version: Option<String>,
    pub latest_schema_version: String,
    pub database_file: String,
    pub unstartable: bool,
    pub backup_dir: String,
    pub backup_count: u32,
    pub applied_migrations: Vec<DbMigrationInfo>,
    pub waived_migrations: Vec<DbWaivedInfo>,
    pub backups: Vec<DbBackupInfo>,
    pub idempotency_scope: String,
    pub injection: DbInjectionStatus,
    pub correlation_id: String,
}

/// `ipc.schema.json#/$defs/DbMigrateResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbMigrateResult {
    pub state: String,
    pub target: String,
    pub schema_version: Option<String>,
    pub applied_count: u32,
    pub waived_count: u32,
    pub applied_migrations: Vec<DbMigrationInfo>,
    pub waived_migrations: Vec<DbWaivedInfo>,
    pub pre_migration_backup_id: Option<String>,
    pub replayed: bool,
    pub correlation_id: String,
}

/// `ipc.schema.json#/$defs/DbBackupResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbBackupResult {
    pub state: String,
    pub backup_id: String,
    pub snapshot_path: String,
    pub metadata_path: String,
    pub snapshot_bytes: u64,
    pub snapshot_sha256: String,
    pub schema_version: Option<String>,
    pub created_at: String,
    pub replayed: bool,
    pub correlation_id: String,
}

/// `ipc.schema.json#/$defs/DbRestoreResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DbRestoreResult {
    pub state: String,
    pub restored_backup_id: String,
    pub pre_restore_backup_id: String,
    pub schema_version: Option<String>,
    pub restored_snapshot_sha256: String,
    pub restored_snapshot_bytes: u64,
    pub replayed: bool,
    pub correlation_id: String,
}

/// A daemon-layer DB failure carrying the stable code the contract reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbCommandError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub correlation_id: String,
}

impl DbCommandError {
    pub fn new(code: &str, message: impl Into<String>, retryable: bool, cid: &str) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            retryable,
            correlation_id: cid.to_string(),
        }
    }

    pub fn invalid(message: impl Into<String>, cid: &str) -> Self {
        Self::new("IPC_INVALID_ARGUMENT", message, false, cid)
    }

    pub fn conflict(message: impl Into<String>, retryable: bool, cid: &str) -> Self {
        Self::new("IDEMPOTENCY_CONFLICT", message, retryable, cid)
    }

    /// Map 005's stable code onto the wire error, with the frozen retry table.
    pub fn from_db(error: DbError, cid: &str) -> Self {
        Self {
            code: error.code().as_str().to_string(),
            message: error.message().to_string(),
            retryable: retryable_for(error.code()),
            correlation_id: cid.to_string(),
        }
    }
}

/// The frozen retryability table from the execution plan.
fn retryable_for(code: DbErrorCode) -> bool {
    match code {
        DbErrorCode::OpenFailed
        | DbErrorCode::PragmaFailed
        | DbErrorCode::BackupFailed
        | DbErrorCode::LockPoisoned => true,
        // Everything else is a deterministic refusal: retrying the same call
        // cannot succeed without operator action.
        _ => false,
    }
}

pub(crate) fn log(line: &str) {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
}

/// Render one caller-supplied value on an audit line.
///
/// `db.restore`'s `backup_id`/`expected_version` are caller input; a newline in
/// either would forge a second audit entry, so control characters are replaced
/// (the daemon rejects the value itself later, but the audit line is written
/// before that check for the early validation paths).
fn audit_token(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|character| {
            if character.is_control() {
                '?'
            } else {
                character
            }
        })
        .collect();
    if cleaned.is_empty() {
        "-".to_string()
    } else {
        cleaned
    }
}

/// The binding fields every `db.restore` audit line must carry.
fn restore_audit_fields(
    backup_id: &str,
    expected_version: &str,
    pre_restore_backup_id: Option<&str>,
) -> String {
    format!(
        "backup_id={} expected_version={} pre_restore_backup_id={}",
        audit_token(backup_id),
        audit_token(expected_version),
        pre_restore_backup_id
            .map(audit_token)
            .unwrap_or_else(|| "-".to_string()),
    )
}

/// Frozen `db.restore` error audit line. A binding that is not known yet is `-`.
fn restore_error_audit_line(
    correlation_id: &str,
    backup_id: &str,
    expected_version: &str,
    pre_restore_backup_id: Option<&str>,
    code: &str,
) -> String {
    format!(
        "[maestro-daemon] command=db.restore outcome=error code={code} correlation_id={correlation_id} {}",
        restore_audit_fields(backup_id, expected_version, pre_restore_backup_id)
    )
}

/// Frozen `db.restore` success audit line.
fn restore_ok_audit_line(
    correlation_id: &str,
    backup_id: &str,
    expected_version: &str,
    pre_restore_backup_id: &str,
    schema_version: &str,
) -> String {
    format!(
        "[maestro-daemon] command=db.restore outcome=ok correlation_id={correlation_id} {} schema_version={}",
        restore_audit_fields(backup_id, expected_version, Some(pre_restore_backup_id)),
        audit_token(schema_version)
    )
}

/// Live DB context owned by one daemon instance.
pub struct DbRuntime {
    db_path: PathBuf,
    backup_dir: PathBuf,
    migrations_dir: PathBuf,
    injection_db_path: PathBuf,
    injection_migrations_dir: PathBuf,
    /// Serialises every mutating operation. `try_lock` makes a concurrent second
    /// mutation report `RESOURCE_BUSY` instead of silently interleaving two
    /// restores over the same file.
    mutation_gate: Mutex<()>,
    /// Process-local idempotency, used only while `command_idempotency` cannot
    /// exist yet (before the first migration).
    session: Mutex<BTreeMap<String, SessionEntry>>,
    /// Last failure code observed for the injection scratch database.
    injection_last_code: Mutex<Option<String>>,
}

#[derive(Debug, Clone)]
struct SessionEntry {
    request_hash: String,
    response_json: Option<String>,
    state: String,
    updated_at_ms: u64,
}

impl DbRuntime {
    /// `root` is the per-user app data directory (the parent of `runtime/`).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let injection_root = root.join("diagnostics");
        let injection_db_path = injection_root.join("failure-injection.db");
        let injection_migrations_dir = injection_root.join("migrations");
        Self {
            db_path: root.join("maestro.db"),
            backup_dir: root.join("backups"),
            migrations_dir: root.join("migrations"),
            injection_db_path,
            injection_migrations_dir,
            mutation_gate: Mutex::new(()),
            session: Mutex::new(BTreeMap::new()),
            injection_last_code: Mutex::new(None),
        }
    }

    fn marker_for(path: &Path) -> PathBuf {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "maestro.db".to_string());
        let mut marker = path.to_path_buf();
        marker.set_file_name(format!("{name}.unstartable"));
        marker
    }

    /// Whether the marker exists for a database path (no handle needed).
    fn is_marked_unstartable_at(path: &Path) -> bool {
        Self::marker_for(path).exists()
    }

    /// Real `db_state` probe used by both `db.getStatus` and `system.getStatus`.
    pub fn probe_state(&self) -> &'static str {
        probe_state_at(&self.db_path)
    }

    pub fn probe_injection_state(&self) -> &'static str {
        probe_state_at(&self.injection_db_path)
    }

    /// Mark stale `processing` rows left by a crashed process as `unknown`.
    ///
    /// Best effort by design: a database that does not exist yet, is marked
    /// unstartable, or has no idempotency table simply has nothing to recover.
    pub fn recover_stale_processing(&self) {
        if !self.db_path.exists() || Self::is_marked_unstartable_at(&self.db_path) {
            return;
        }
        let Ok(db) = Db::open(&DbConfig::new(self.db_path.clone())) else {
            return;
        };
        if !idempotency_table_exists(&db).unwrap_or(false) {
            return;
        }
        let now = rfc3339_from_ms(now_ms());
        let cutoff = rfc3339_from_ms(now_ms().saturating_sub(IDEMPOTENCY_IN_PROGRESS_TTL_MS));
        let _ = db.with(|connection| {
            connection
                .execute(
                    "UPDATE command_idempotency SET state = 'unknown', updated_at = ?1 \
                     WHERE state = 'processing' AND updated_at < ?2",
                    [now.as_str(), cutoff.as_str()],
                )
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::LockPoisoned,
                        "recover stale idempotency rows",
                        error,
                    )
                })?;
            Ok(())
        });
    }

    // ------------------------------------------------------------------
    // db.getStatus
    // ------------------------------------------------------------------

    pub fn get_status(&self, correlation_id: &str) -> DbStatusResult {
        let state = self.probe_state();
        let mut schema_version = None;
        let mut applied_migrations = Vec::new();
        let mut waived_migrations = Vec::new();
        let mut idempotency_scope = "session_only";
        if self.db_path.exists() && !Self::is_marked_unstartable_at(&self.db_path) {
            if let Ok(db) = Db::open(&DbConfig::new(self.db_path.clone())) {
                schema_version = db.schema_version().ok().flatten();
                if idempotency_table_exists(&db).unwrap_or(false) {
                    idempotency_scope = "persistent";
                }
                if schema_version.is_some() {
                    if let Ok((applied, waived)) = describe_migrations(&db, &self.migrations_dir) {
                        applied_migrations = applied;
                        waived_migrations = waived;
                    }
                }
            }
        }
        let backups = self.list_backups();
        let injection_state = self.probe_injection_state();
        let marker = Self::marker_for(&self.injection_db_path);
        let marker_exists = marker.exists();
        let last_error_code = if marker_exists {
            marker_error_code(&marker).or_else(|| self.injection_last_code())
        } else {
            self.injection_last_code()
        };
        let injection = DbInjectionStatus {
            target_database: self.injection_db_path.display().to_string(),
            migration_file: INJECTION_MIGRATION_FILE.to_string(),
            failure_kind: INJECTION_FAILURE_KIND.to_string(),
            db_state: injection_state.to_string(),
            last_error_code,
            unstartable: injection_state == UNSTARTABLE,
            unstartable_marker: if marker_exists {
                Some(marker.display().to_string())
            } else {
                None
            },
        };
        let result = DbStatusResult {
            db_state: state.to_string(),
            schema_version,
            latest_schema_version: latest_published_version().to_string(),
            database_file: self.db_path.display().to_string(),
            unstartable: state == UNSTARTABLE || Self::is_marked_unstartable_at(&self.db_path),
            backup_dir: self.backup_dir.display().to_string(),
            backup_count: u32::try_from(backups.len()).unwrap_or(u32::MAX),
            applied_migrations,
            waived_migrations,
            backups,
            idempotency_scope: idempotency_scope.to_string(),
            injection,
            correlation_id: correlation_id.to_string(),
        };
        log(&format!(
            "[maestro-daemon] command=db.getStatus outcome=ok correlation_id={correlation_id} db_state={} schema_version={} backup_count={} idempotency_scope={}",
            result.db_state,
            result.schema_version.as_deref().unwrap_or("-"),
            result.backup_count,
            result.idempotency_scope
        ));
        result
    }

    fn injection_last_code(&self) -> Option<String> {
        self.injection_last_code
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    /// Enumerate snapshots through the public 005 seam.
    ///
    /// 005 has no `BackupStore::list()`, so the backup directory is enumerated
    /// and each candidate id is accepted only if `snapshot_path`/`metadata_path`
    /// round-trip back to the exact file that was found; the record itself still
    /// comes from the public `load()`, never from parsing `.meta` text here.
    fn list_backups(&self) -> Vec<DbBackupInfo> {
        // `db.getStatus` is declared read-only and must not create directories as
        // a side effect. `BackupStore::new` creates `backups/`, so it is only
        // constructed when the directory already exists.
        if !self.backup_dir.exists() {
            return Vec::new();
        }
        let Ok(entries) = std::fs::read_dir(&self.backup_dir) else {
            return Vec::new();
        };
        let Ok(store) = BackupStore::new(&self.backup_dir) else {
            return Vec::new();
        };
        let mut backups = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Some(candidate) = name.strip_suffix(".db") else {
                continue;
            };
            let Ok(id) = BackupId::new(candidate.to_string()) else {
                continue;
            };
            if !same_path(&store.snapshot_path(&id), &path) || !store.metadata_path(&id).exists() {
                continue;
            }
            let Ok(record) = store.load(&id) else {
                continue;
            };
            backups.push(DbBackupInfo {
                backup_id: record.metadata.backup_id.clone(),
                schema_version: record.metadata.schema_version.clone(),
                created_at: record.metadata.created_at_utc.clone(),
                bytes: record.metadata.snapshot_bytes,
                sha256: record.metadata.snapshot_sha256.clone(),
            });
        }
        backups.sort_by(|left, right| {
            (left.created_at.as_str(), left.backup_id.as_str())
                .cmp(&(right.created_at.as_str(), right.backup_id.as_str()))
        });
        backups
    }

    // ------------------------------------------------------------------
    // Built-in jobs seed (S2-I): embedded authoritative data, applied inside
    // the db.migrate transaction boundary after a successful migration.
    // ------------------------------------------------------------------

    /// Seed the 10 built-in jobs declared in `data/builtin-jobs/v1.0.0.json`.
    ///
    /// Identification: `role_definitions.role_id` is `builtin:<job_key>` and
    /// `role_versions.builtin_key` is `<job_key>`; user-created roles always
    /// have `builtin_key = NULL` and are never touched. Both signals are
    /// checked: a `builtin_key` version joined to a live role definition means
    /// "already seeded", while orphan versions with that `builtin_key` (a
    /// deleted role definition) drive version_no increment so history is kept.
    fn seed_builtin_jobs(&self, correlation_id: &str) -> Result<(), DbCommandError> {
        let jobs: Vec<BuiltinJob> = serde_json::from_str(BUILTIN_JOBS_JSON).map_err(|error| {
            DbCommandError::new(
                "IPC_ERROR",
                format!("built-in job data is unreadable: {error}"),
                false,
                correlation_id,
            )
        })?;
        let db = Db::open(&DbConfig::new(self.db_path.clone()))
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let now = rfc3339_from_ms(now_ms());
        db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::MigrationFailed,
                    "begin built-in job seed",
                    error,
                )
            })?;
            for job in &jobs {
                let role_id = builtin_role_id(&job.job_key);
                let already_seeded: Option<String> = tx
                    .query_row(
                        "SELECT rv.role_id FROM role_versions rv \
                         JOIN role_definitions rd ON rd.role_id = rv.role_id \
                         WHERE rv.builtin_key = ?1 \
                         ORDER BY rv.version_no DESC LIMIT 1",
                        params![job.job_key],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            "check built-in job seed",
                            error,
                        )
                    })?;
                if already_seeded.is_some() {
                    continue;
                }
                // A deleted built-in role is recreated as a new version above
                // its remaining history; never overwrite an existing version.
                let next_version: i64 = tx
                    .query_row(
                        "SELECT COALESCE(MAX(version_no), 0) + 1 FROM role_versions \
                         WHERE builtin_key = ?1",
                        params![job.job_key],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            "next built-in job version",
                            error,
                        )
                    })?;
                let version_id = builtin_role_version_id(&job.job_key, next_version);
                tx.execute(
                    "INSERT INTO role_definitions \
                     (role_id, name, status, current_version_id, created_at, updated_at) \
                     VALUES (?1, ?2, 'published', ?3, ?4, ?4) \
                     ON CONFLICT(role_id) DO UPDATE SET \
                       name = excluded.name, status = 'published', \
                       current_version_id = excluded.current_version_id, \
                       updated_at = excluded.updated_at",
                    params![role_id, job.name, version_id, now],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::MigrationFailed, "insert built-in role", error)
                })?;
                tx.execute(
                    "INSERT INTO role_versions \
                     (role_version_id, role_id, version_no, description, responsibility, \
                      skills_json, capability_requirements_json, input_schema_json, \
                      output_schema_json, acceptance_rules_json, status, created_at, \
                      published_at, prompt, execution_rules, skill_catalog, builtin_key) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '{}', '{}', '[]', 'published', \
                             ?8, ?8, ?9, ?10, ?11, ?12) \
                     ON CONFLICT(role_version_id) DO NOTHING",
                    params![
                        version_id,
                        role_id,
                        next_version,
                        job.definition,
                        job.responsibility,
                        json_array_from_delimited(&job.core_skills, '、'),
                        json_array_from_lines(&job.capability_requirements),
                        now,
                        job.prompt,
                        job.execution_rules,
                        job.skill_catalog,
                        job.job_key,
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::MigrationFailed,
                        "insert built-in version",
                        error,
                    )
                })?;
            }
            tx.commit().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::MigrationFailed,
                    "commit built-in job seed",
                    error,
                )
            })?;
            Ok(())
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))
    }

    // ------------------------------------------------------------------
    // Built-in workflows seed (S2-I), inside the db.migrate boundary after
    // the built-in jobs seed so every required_role_version_id resolves.
    // ------------------------------------------------------------------

    /// Seed the 4 built-in workflows declared in
    /// `data/builtin-workflows/v1.0.0.json`.
    ///
    /// Identification: `workflow_definitions.workflow_id` is
    /// `builtin:<workflow_key>` and `workflow_versions.builtin_key` is
    /// `<workflow_key>`; user-created workflows always have
    /// `builtin_key = NULL` and are never touched. A `builtin_key` version
    /// joined to a live definition means "already seeded"; orphan versions
    /// with that key (a deleted built-in definition) drive version_no
    /// increment so history and old Run snapshots survive recovery.
    fn seed_builtin_workflows(&self, correlation_id: &str) -> Result<(), DbCommandError> {
        let asset: Value = serde_json::from_str(BUILTIN_WORKFLOWS_JSON).map_err(|error| {
            DbCommandError::new(
                "IPC_ERROR",
                format!("built-in workflow data is unreadable: {error}"),
                false,
                correlation_id,
            )
        })?;
        let workflows = asset
            .get("workflows")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                DbCommandError::new(
                    "IPC_ERROR",
                    "built-in workflow data has no workflows array",
                    false,
                    correlation_id,
                )
            })?;
        let db = Db::open(&DbConfig::new(self.db_path.clone()))
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let now = rfc3339_from_ms(now_ms());
        db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::MigrationFailed,
                    "begin built-in workflow seed",
                    error,
                )
            })?;
            for workflow in workflows {
                let builtin_key = workflow
                    .get("workflow_key")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            "built-in workflow has no workflow_key",
                            "missing workflow_key",
                        )
                    })?;
                let name = workflow
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(builtin_key);
                let description = workflow
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let workflow_id = format!("builtin:{builtin_key}");
                let already_seeded: Option<String> = tx
                    .query_row(
                        "SELECT wv.workflow_id FROM workflow_versions wv \
                         JOIN workflow_definitions wd ON wd.workflow_id = wv.workflow_id \
                         WHERE wv.builtin_key = ?1 \
                         ORDER BY wv.version_no DESC LIMIT 1",
                        params![builtin_key],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            "check built-in workflow seed",
                            error,
                        )
                    })?;
                if already_seeded.is_some() {
                    continue;
                }
                let next_version: i64 = tx
                    .query_row(
                        "SELECT COALESCE(MAX(version_no), 0) + 1 FROM workflow_versions \
                         WHERE builtin_key = ?1",
                        params![builtin_key],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            "next built-in workflow version",
                            error,
                        )
                    })?;
                let version_id = format!("builtin:{builtin_key}:v{next_version}");
                let definition_json = workflow.to_string();
                tx.execute(
                    "INSERT INTO workflow_definitions \
                     (workflow_id, name, status, current_version_id, created_at, updated_at) \
                     VALUES (?1, ?2, 'published', ?3, ?4, ?4) \
                     ON CONFLICT(workflow_id) DO UPDATE SET \
                       name = excluded.name, status = 'published', \
                       current_version_id = excluded.current_version_id, \
                       updated_at = excluded.updated_at",
                    params![workflow_id, name, version_id, now],
                )
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::MigrationFailed,
                        "insert built-in workflow",
                        error,
                    )
                })?;
                tx.execute(
                    "INSERT INTO workflow_versions \
                     (workflow_version_id, workflow_id, version_no, description, \
                      definition_json, max_rework_rounds, status, created_at, published_at, \
                      builtin_key) \
                     VALUES (?1, ?2, ?3, ?4, ?5, 3, 'published', ?6, ?6, ?7) \
                     ON CONFLICT(workflow_version_id) DO NOTHING",
                    params![
                        version_id,
                        workflow_id,
                        next_version,
                        description,
                        definition_json,
                        now,
                        builtin_key,
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::MigrationFailed,
                        "insert built-in workflow version",
                        error,
                    )
                })?;
                let nodes = workflow
                    .get("nodes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for (index, node) in nodes.iter().enumerate() {
                    let node_key = node.get("node_key").and_then(Value::as_str).unwrap_or("");
                    let title = node
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or(node_key);
                    let node_type = node
                        .get("node_type")
                        .and_then(Value::as_str)
                        .unwrap_or("agent_task");
                    let role_id = node
                        .get("required_role_version_id")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let template = node
                        .get("instruction_template")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let node_config = serde_json::json!({
                        "stage": node.get("stage").cloned().unwrap_or(Value::Null),
                        "gate_id": node.get("gate_id").cloned().unwrap_or(Value::Null),
                        "stage_card_id": node.get("stage_card_id").cloned().unwrap_or(Value::Null),
                    })
                    .to_string();
                    let node_id = format!("nd-{version_id}-{index}");
                    tx.execute(
                        "INSERT INTO workflow_nodes \
                         (node_definition_id, workflow_version_id, node_key, title, node_type, \
                          required_role_version_id, instruction_template, node_config_json) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                         ON CONFLICT(node_definition_id) DO NOTHING",
                        params![
                            node_id,
                            version_id,
                            node_key,
                            title,
                            node_type,
                            role_id,
                            template,
                            node_config,
                        ],
                    )
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            "insert built-in workflow node",
                            error,
                        )
                    })?;
                }
                let edges = workflow
                    .get("edges")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for (index, edge) in edges.iter().enumerate() {
                    let from = edge
                        .get("from_node_key")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let to = edge
                        .get("to_node_key")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let edge_id = format!("ed-{version_id}-{index}");
                    tx.execute(
                        "INSERT INTO workflow_edges \
                         (edge_id, workflow_version_id, from_node_key, to_node_key) \
                         VALUES (?1, ?2, ?3, ?4) \
                         ON CONFLICT(edge_id) DO NOTHING",
                        params![edge_id, version_id, from, to],
                    )
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            "insert built-in workflow edge",
                            error,
                        )
                    })?;
                }
            }
            tx.commit().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::MigrationFailed,
                    "commit built-in workflow seed",
                    error,
                )
            })?;
            Ok(())
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))
    }

    // ------------------------------------------------------------------
    // db.migrate
    // ------------------------------------------------------------------

    pub fn migrate(
        &self,
        correlation_id: &str,
        idempotency_key: &str,
        failure_injection: &str,
    ) -> Result<DbMigrateResult, DbCommandError> {
        if idempotency_key.trim().is_empty() {
            return Err(DbCommandError::invalid(
                "idempotency_key must not be empty",
                correlation_id,
            ));
        }
        let injection = match failure_injection {
            "none" => false,
            "broken_initial" => true,
            other => {
                return Err(DbCommandError::invalid(
                    format!(
                        "failure_injection must be \"none\" or \"broken_initial\", got {other:?}"
                    ),
                    correlation_id,
                ))
            }
        };
        let target_label = if injection {
            "INJECTION_SCRATCH"
        } else {
            "MAIN"
        };
        let target_path = if injection {
            &self.injection_db_path
        } else {
            &self.db_path
        };
        let _gate = self.acquire_gate(correlation_id)?;

        if !injection {
            self.ensure_migrations_dir(correlation_id)?;
        }

        let scope = target_scope_for_path(target_path);
        let key = scoped_idempotency_key("db.migrate", &scope, idempotency_key);
        let hash = request_hash(serde_json::json!({ "failure_injection": failure_injection }));

        // The idempotency backend is the main database. For the injection target
        // that is a *different* file, so replay detection must run before the
        // scratch database is recreated; otherwise a replay would reset it again.
        let idem_db = if injection {
            self.open_idempotency_db()
        } else if self.db_path.exists() && !Self::is_marked_unstartable_at(&self.db_path) {
            Db::open(&DbConfig::new(self.db_path.clone())).ok()
        } else {
            None
        };
        let idem_ref = idem_db
            .as_ref()
            .filter(|db| idempotency_table_exists(db).unwrap_or(false));

        match self.idempotency_check(idem_ref, &key, &hash, correlation_id)? {
            IdempotencyCheck::Replay(response) => {
                if let Some(error) = replay_error(&response, correlation_id) {
                    log(&format!(
                        "[maestro-daemon] command=db.migrate outcome=idempotent_replay code={} correlation_id={correlation_id} target={target_label}",
                        error.code
                    ));
                    return Err(error);
                }
                let stored: DbMigrateResult = serde_json::from_str(&response).map_err(|error| {
                    DbCommandError::new(
                        "IPC_ERROR",
                        format!("stored db.migrate result is unreadable: {error}"),
                        true,
                        correlation_id,
                    )
                })?;
                let mut replayed = stored;
                replayed.state = "IDEMPOTENT_REPLAY".to_string();
                replayed.replayed = true;
                replayed.correlation_id = correlation_id.to_string();
                log(&format!(
                    "[maestro-daemon] command=db.migrate outcome=idempotent_replay correlation_id={correlation_id} target={target_label} state={} schema_version={}",
                    replayed.state,
                    replayed.schema_version.as_deref().unwrap_or("-")
                ));
                return Ok(replayed);
            }
            IdempotencyCheck::Conflict(error) => return Err(error),
            IdempotencyCheck::Proceed => {}
        }

        self.idempotency_begin(idem_ref, &key, "db.migrate", &hash, correlation_id)?;

        if injection {
            self.prepare_injection(correlation_id)?;
        }

        let migrations_dir = if injection {
            self.injection_migrations_dir.clone()
        } else {
            self.migrations_dir.clone()
        };
        let db = match Db::open(&DbConfig::new(target_path.clone())) {
            Ok(db) => db,
            Err(error) => {
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.migrate",
                    &hash,
                    error,
                    correlation_id,
                    None,
                ))
            }
        };

        let expected = if injection {
            None
        } else {
            Some(latest_published_version())
        };
        let store = match BackupStore::new(&self.backup_dir) {
            Ok(store) => store,
            Err(error) => {
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.migrate",
                    &hash,
                    error,
                    correlation_id,
                    None,
                ))
            }
        };
        let runner = MigrationRunner::new(&db, migrations_dir).with_backups(store);
        let report = match runner.migrate(expected) {
            Ok(report) => report,
            Err(error) => {
                if injection {
                    *self
                        .injection_last_code
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner()) =
                        Some(error.code().as_str().to_string());
                }
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.migrate",
                    &hash,
                    error,
                    correlation_id,
                    None,
                ));
            }
        };

        // Tolerating pre-existing dangling references is a policy decision, so it
        // must leave a trace in the operational log even though it succeeds. The
        // IPC contract is unchanged: `db.migrate` still reports only counts and
        // versions, and this line is what an operator greps when a database that
        // already carried damage gets upgraded.
        if !report.tolerated_foreign_key_violations.is_empty() {
            let detail = report
                .tolerated_foreign_key_violations
                .iter()
                .take(5)
                .map(|violation| violation.describe())
                .collect::<Vec<_>>()
                .join("; ");
            log(&format!(
                "[maestro-daemon] command=db.migrate outcome=ok event=foreign_key_violations_tolerated \
                 correlation_id={correlation_id} target={} count={} detail={detail}",
                target_label,
                report.tolerated_foreign_key_violations.len()
            ));
        }
        let applied: Vec<DbMigrationInfo> = report
            .applied
            .iter()
            .map(|migration| DbMigrationInfo {
                version: migration.version,
                file_name: format!("{:04}_{}.sql", migration.version, migration.name),
                checksum: migration.checksum.clone(),
            })
            .collect();
        // 005's report also lists already-applied migrations as "waived"; the
        // status contract means "not applicable to this database", so the
        // already-applied reason is filtered out here.
        let waived: Vec<DbWaivedInfo> = report
            .waived
            .iter()
            .filter(|migration| migration.reason != "already applied and recorded")
            .map(|migration| DbWaivedInfo {
                version: migration.version,
                file_name: migration.file_name.clone(),
                reason: migration.reason.clone(),
            })
            .collect();
        let result = DbMigrateResult {
            state: if report.is_noop() { "NOOP" } else { "MIGRATED" }.to_string(),
            target: target_label.to_string(),
            schema_version: report.schema_version.clone(),
            applied_count: u32::try_from(applied.len()).unwrap_or(u32::MAX),
            waived_count: u32::try_from(waived.len()).unwrap_or(u32::MAX),
            applied_migrations: applied,
            waived_migrations: waived,
            pre_migration_backup_id: report
                .pre_migration_backup
                .as_ref()
                .map(|record| record.id.as_str().to_string()),
            replayed: false,
            correlation_id: correlation_id.to_string(),
        };
        if injection {
            *self
                .injection_last_code
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()) = None;
        }
        // After a fresh main migration the table exists for the first time, so
        // finish against the target handle (it is the main database) and switch
        // this key from session-only to persistent.
        let finish_db = if injection { idem_ref } else { Some(&db) };
        // The first successful main migration begins session-only and ends
        // persistent; the audit line records both so the transition is visible.
        let started_scope = if idem_ref.is_some() {
            "persistent"
        } else {
            "session_only"
        };
        if let Err(error) = self.idempotency_finish(
            finish_db,
            &key,
            "db.migrate",
            &hash,
            &result,
            correlation_id,
        ) {
            log(&format!(
                "[maestro-daemon] command=db.migrate outcome=error code={} correlation_id={} target={} state={} schema_version={}",
                error.code,
                error.correlation_id,
                result.target,
                result.state,
                result.schema_version.as_deref().unwrap_or("-")
            ));
            return Err(error);
        }
        // Built-in jobs are seeded only for the real main database after a
        // successful migration; failure injection never seeds the main DB.
        // The seed is idempotent on builtin_key, including replay calls.
        if !injection {
            // Both seeds are idempotent; workflows depend on built-in jobs.
            let seed_result = self
                .seed_builtin_jobs(correlation_id)
                .and_then(|()| self.seed_builtin_workflows(correlation_id));
            if let Err(error) = seed_result {
                // The idempotency record was already written; downgrade it so a
                // replay cannot report success for a database without the seed.
                let stored = serde_json::json!({
                    "code": error.code,
                    "message": error.message,
                    "retryable": error.retryable,
                })
                .to_string();
                let _ = self.write_idempotency(
                    finish_db,
                    &key,
                    "db.migrate",
                    &hash,
                    &stored,
                    STATE_FAILED,
                    correlation_id,
                );
                log(&format!(
                    "[maestro-daemon] command=db.migrate outcome=error code={} correlation_id={} target={} state=SEED_FAILED",
                    error.code, error.correlation_id, result.target
                ));
                return Err(error);
            }
        }
        log(&format!(
            "[maestro-daemon] command=db.migrate outcome=ok correlation_id={correlation_id} target={} state={} schema_version={} applied={} waived={} idempotency_scope={} idempotency_scope_start={}",
            result.target,
            result.state,
            result.schema_version.as_deref().unwrap_or("-"),
            result.applied_count,
            result.waived_count,
            if finish_db.is_some() { "persistent" } else { "session_only" },
            started_scope
        ));
        Ok(result)
    }

    // ------------------------------------------------------------------
    // db.backup
    // ------------------------------------------------------------------

    pub fn backup(
        &self,
        correlation_id: &str,
        idempotency_key: &str,
    ) -> Result<DbBackupResult, DbCommandError> {
        if idempotency_key.trim().is_empty() {
            return Err(DbCommandError::invalid(
                "idempotency_key must not be empty",
                correlation_id,
            ));
        }
        if !self.db_path.exists() {
            return Err(DbCommandError::invalid(
                "database is not initialized; run db.migrate first",
                correlation_id,
            ));
        }
        let _gate = self.acquire_gate(correlation_id)?;
        let db = Db::open(&DbConfig::new(self.db_path.clone()))
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if db
            .schema_version()
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
            .is_none()
        {
            return Err(DbCommandError::invalid(
                "database is not initialized; run db.migrate first",
                correlation_id,
            ));
        }
        let idem_ref = if idempotency_table_exists(&db).unwrap_or(false) {
            Some(&db)
        } else {
            None
        };
        let scope = target_scope_for_path(&self.db_path);
        let key = scoped_idempotency_key("db.backup", &scope, idempotency_key);
        let hash = request_hash(serde_json::json!({}));
        match self.idempotency_check(idem_ref, &key, &hash, correlation_id)? {
            IdempotencyCheck::Replay(response) => {
                if let Some(error) = replay_error(&response, correlation_id) {
                    log(&format!(
                        "[maestro-daemon] command=db.backup outcome=idempotent_replay code={} correlation_id={correlation_id}",
                        error.code
                    ));
                    return Err(error);
                }
                let stored: DbBackupResult = serde_json::from_str(&response).map_err(|error| {
                    DbCommandError::new(
                        "IPC_ERROR",
                        format!("stored db.backup result is unreadable: {error}"),
                        true,
                        correlation_id,
                    )
                })?;
                let mut replayed = stored;
                replayed.state = "IDEMPOTENT_REPLAY".to_string();
                replayed.replayed = true;
                replayed.correlation_id = correlation_id.to_string();
                log(&format!(
                    "[maestro-daemon] command=db.backup outcome=idempotent_replay correlation_id={correlation_id} backup_id={}",
                    replayed.backup_id
                ));
                return Ok(replayed);
            }
            IdempotencyCheck::Conflict(error) => return Err(error),
            IdempotencyCheck::Proceed => {}
        }
        self.idempotency_begin(idem_ref, &key, "db.backup", &hash, correlation_id)?;
        let store = match BackupStore::new(&self.backup_dir) {
            Ok(store) => store,
            Err(error) => {
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.backup",
                    &hash,
                    error,
                    correlation_id,
                    None,
                ))
            }
        };
        let record = match store.create(&db) {
            Ok(record) => record,
            Err(error) => {
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.backup",
                    &hash,
                    error,
                    correlation_id,
                    None,
                ))
            }
        };
        let result = DbBackupResult {
            state: "BACKED_UP".to_string(),
            backup_id: record.metadata.backup_id.clone(),
            snapshot_path: record.snapshot_path.display().to_string(),
            metadata_path: record.metadata_path.display().to_string(),
            snapshot_bytes: record.metadata.snapshot_bytes,
            snapshot_sha256: record.metadata.snapshot_sha256.clone(),
            schema_version: record.metadata.schema_version.clone(),
            created_at: record.metadata.created_at_utc.clone(),
            replayed: false,
            correlation_id: correlation_id.to_string(),
        };
        if let Err(error) =
            self.idempotency_finish(idem_ref, &key, "db.backup", &hash, &result, correlation_id)
        {
            log(&format!(
                "[maestro-daemon] command=db.backup outcome=error code={} correlation_id={} backup_id={} schema_version={}",
                error.code,
                error.correlation_id,
                result.backup_id,
                result.schema_version.as_deref().unwrap_or("-")
            ));
            return Err(error);
        }
        log(&format!(
            "[maestro-daemon] command=db.backup outcome=ok correlation_id={correlation_id} backup_id={} schema_version={} snapshot_bytes={} snapshot_sha256={}",
            result.backup_id,
            result.schema_version.as_deref().unwrap_or("-"),
            result.snapshot_bytes,
            result.snapshot_sha256
        ));
        Ok(result)
    }

    // ------------------------------------------------------------------
    // db.restore
    // ------------------------------------------------------------------

    pub fn restore(
        &self,
        correlation_id: &str,
        idempotency_key: &str,
        backup_id: &str,
        expected_version: &str,
        confirm: bool,
    ) -> Result<DbRestoreResult, DbCommandError> {
        // Every error path is audited with the same binding fields the success
        // line carries (WP-D freezes `backup_id`/`expected_version` on
        // `outcome=ok|error`). A binding that is not known yet is rendered `-`.
        let audit = |code: &str, pre_restore_backup_id: Option<&str>| {
            log(&restore_error_audit_line(
                correlation_id,
                backup_id,
                expected_version,
                pre_restore_backup_id,
                code,
            ));
        };

        if !confirm {
            let error = DbCommandError::invalid(
                "db.restore requires confirm: true; no side effect was performed",
                correlation_id,
            );
            audit(&error.code, None);
            return Err(error);
        }
        if idempotency_key.trim().is_empty() {
            let error =
                DbCommandError::invalid("idempotency_key must not be empty", correlation_id);
            audit(&error.code, None);
            return Err(error);
        }
        if expected_version.trim().is_empty() {
            let error =
                DbCommandError::invalid("expected_version must not be empty", correlation_id);
            audit(&error.code, None);
            return Err(error);
        }
        // Rejecting the id before any open/backup is what keeps a hostile value
        // from steering a file write outside the backup directory.
        let id = match BackupId::new(backup_id.to_string()) {
            Ok(id) => id,
            Err(error) => {
                let error = DbCommandError::invalid(
                    format!("backup_id is not a valid backup id: {}", error.message()),
                    correlation_id,
                );
                audit(&error.code, None);
                return Err(error);
            }
        };
        let _gate = match self.acquire_gate(correlation_id) {
            Ok(gate) => gate,
            Err(error) => {
                audit(&error.code, None);
                return Err(error);
            }
        };
        // Restore is the sanctioned recovery path, so the escape hatch is
        // required: `Db::open` fails closed on a marked database.
        let db = match Db::open_for_restore(&DbConfig::new(self.db_path.clone())) {
            Ok(db) => db,
            Err(error) => {
                let error = DbCommandError::from_db(error, correlation_id);
                audit(&error.code, None);
                return Err(error);
            }
        };
        let idem_ref = if idempotency_table_exists(&db).unwrap_or(false) {
            Some(&db)
        } else {
            None
        };
        let scope = id.as_str();
        let key = scoped_idempotency_key("db.restore", scope, idempotency_key);
        let hash = request_hash(serde_json::json!({
            "backup_id": backup_id,
            "expected_version": expected_version,
            "confirm": confirm,
        }));
        let check = match self.idempotency_check(idem_ref, &key, &hash, correlation_id) {
            Ok(check) => check,
            Err(error) => {
                audit(&error.code, None);
                return Err(error);
            }
        };
        match check {
            IdempotencyCheck::Replay(response) => {
                if let Some(error) = replay_error(&response, correlation_id) {
                    log(&format!(
                        "[maestro-daemon] command=db.restore outcome=idempotent_replay code={} correlation_id={correlation_id} {}",
                        error.code,
                        restore_audit_fields(backup_id, expected_version, None)
                    ));
                    return Err(error);
                }
                let stored: DbRestoreResult = match serde_json::from_str(&response) {
                    Ok(stored) => stored,
                    Err(error) => {
                        let error = DbCommandError::new(
                            "IPC_ERROR",
                            format!("stored db.restore result is unreadable: {error}"),
                            true,
                            correlation_id,
                        );
                        audit(&error.code, None);
                        return Err(error);
                    }
                };
                let mut replayed = stored;
                replayed.state = "IDEMPOTENT_REPLAY".to_string();
                replayed.replayed = true;
                replayed.correlation_id = correlation_id.to_string();
                log(&format!(
                    "[maestro-daemon] command=db.restore outcome=idempotent_replay correlation_id={correlation_id} {} schema_version={}",
                    restore_audit_fields(
                        backup_id,
                        expected_version,
                        Some(&replayed.pre_restore_backup_id)
                    ),
                    replayed.schema_version.as_deref().unwrap_or("-")
                ));
                return Ok(replayed);
            }
            IdempotencyCheck::Conflict(error) => {
                audit(&error.code, None);
                return Err(error);
            }
            IdempotencyCheck::Proceed => {}
        }

        let audit_fields = restore_audit_fields(backup_id, expected_version, None);
        let store = match BackupStore::new(&self.backup_dir) {
            Ok(store) => store,
            Err(error) => {
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.restore",
                    &hash,
                    error,
                    correlation_id,
                    Some(&audit_fields),
                ))
            }
        };
        let record = match store.load(&id) {
            Ok(record) => record,
            Err(error) => {
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.restore",
                    &hash,
                    error,
                    correlation_id,
                    Some(&audit_fields),
                ))
            }
        };
        // The version binding is checked here, before 005 takes its safety
        // snapshot: a mismatch must leave zero side effects.
        if record.metadata.schema_version.as_deref() != Some(expected_version) {
            let error = DbError::new(
                DbErrorCode::RestoreVersionMismatch,
                format!(
                    "snapshot {id} holds schema version {:?}, caller expects {expected_version}",
                    record.metadata.schema_version
                ),
            );
            return Err(self.finish_error(
                idem_ref,
                &key,
                "db.restore",
                &hash,
                error,
                correlation_id,
                Some(&audit_fields),
            ));
        }
        if let Err(error) =
            self.idempotency_begin(idem_ref, &key, "db.restore", &hash, correlation_id)
        {
            audit(&error.code, None);
            return Err(error);
        }
        let outcome = match store.restore(&db, &id, Some(expected_version)) {
            Ok(outcome) => outcome,
            Err(error) => {
                return Err(self.finish_error(
                    idem_ref,
                    &key,
                    "db.restore",
                    &hash,
                    error,
                    correlation_id,
                    Some(&audit_fields),
                ))
            }
        };
        // The pre-restore snapshot is 005's automatic safety backup. Its presence
        // is a command-layer hard assertion, not a hope.
        if outcome.pre_restore.snapshot_path.as_os_str().is_empty()
            || !outcome.pre_restore.snapshot_path.exists()
        {
            let error = DbError::new(
                DbErrorCode::RestoreFailed,
                "005 restore returned no pre-restore snapshot on disk",
            );
            let pre_restore_backup_id = outcome.pre_restore.metadata.backup_id.as_str();
            let fields =
                restore_audit_fields(backup_id, expected_version, Some(pre_restore_backup_id));
            return Err(self.finish_error(
                idem_ref,
                &key,
                "db.restore",
                &hash,
                error,
                correlation_id,
                Some(&fields),
            ));
        }
        let result = DbRestoreResult {
            state: "RESTORED".to_string(),
            restored_backup_id: outcome.restored.metadata.backup_id.clone(),
            pre_restore_backup_id: outcome.pre_restore.metadata.backup_id.clone(),
            schema_version: outcome.restored.metadata.schema_version.clone(),
            restored_snapshot_sha256: outcome.restored.metadata.snapshot_sha256.clone(),
            restored_snapshot_bytes: outcome.restored.metadata.snapshot_bytes,
            replayed: false,
            correlation_id: correlation_id.to_string(),
        };
        // The restore replaced the database, including the idempotency row written
        // above. Re-insert this restore's own completed row into the restored
        // database so a same-key replay stays side-effect free (scenario 03).
        let finish_db = if idempotency_table_exists(&db).unwrap_or(false) {
            Some(&db)
        } else {
            None
        };
        if let Err(error) = self.idempotency_finish(
            finish_db,
            &key,
            "db.restore",
            &hash,
            &result,
            correlation_id,
        ) {
            // The replacement already happened; audit the ledger-write failure
            // with the real correlation id and the same bindings, then report it.
            log(&restore_error_audit_line(
                correlation_id,
                backup_id,
                expected_version,
                Some(&result.pre_restore_backup_id),
                &error.code,
            ));
            return Err(error);
        }
        log(&restore_ok_audit_line(
            correlation_id,
            backup_id,
            expected_version,
            &result.pre_restore_backup_id,
            result.schema_version.as_deref().unwrap_or("-"),
        ));
        Ok(result)
    }

    // ------------------------------------------------------------------
    // Internals
    // ------------------------------------------------------------------

    fn acquire_gate(
        &self,
        correlation_id: &str,
    ) -> Result<std::sync::MutexGuard<'_, ()>, DbCommandError> {
        self.mutation_gate.try_lock().map_err(|_| {
            DbCommandError::new(
                "RESOURCE_BUSY",
                "another DB mutation is already in progress",
                true,
                correlation_id,
            )
        })
    }

    fn ensure_migrations_dir(&self, correlation_id: &str) -> Result<(), DbCommandError> {
        std::fs::create_dir_all(&self.migrations_dir).map_err(|error| {
            DbCommandError::new(
                "DB_OPEN_FAILED",
                format!(
                    "cannot create migrations directory {}: {error}",
                    self.migrations_dir.display()
                ),
                true,
                correlation_id,
            )
        })?;
        for (name, bytes) in PUBLISHED_MIGRATION_FILES {
            let path = self.migrations_dir.join(name);
            if path.exists() {
                // Never rewrite an existing file: if it was edited after being
                // applied, 005's checksum ledger must report the mismatch instead
                // of this layer silently healing it.
                continue;
            }
            std::fs::write(&path, bytes).map_err(|error| {
                DbCommandError::new(
                    "DB_OPEN_FAILED",
                    format!("cannot write migration {}: {error}", path.display()),
                    true,
                    correlation_id,
                )
            })?;
        }
        Ok(())
    }

    /// Recreate the fixed diagnostics scratch database with one real, broken
    /// migration. The main database is never the injection target.
    fn prepare_injection(&self, correlation_id: &str) -> Result<(), DbCommandError> {
        std::fs::create_dir_all(&self.injection_migrations_dir).map_err(|error| {
            DbCommandError::new(
                "DB_OPEN_FAILED",
                format!(
                    "cannot create injection directory {}: {error}",
                    self.injection_migrations_dir.display()
                ),
                true,
                correlation_id,
            )
        })?;
        let migration_path = self.injection_migrations_dir.join(INJECTION_MIGRATION_FILE);
        std::fs::write(&migration_path, INJECTION_SQL).map_err(|error| {
            DbCommandError::new(
                "DB_OPEN_FAILED",
                format!(
                    "cannot write injected migration {}: {error}",
                    migration_path.display()
                ),
                true,
                correlation_id,
            )
        })?;
        for path in [
            self.injection_db_path.clone(),
            with_suffix(&self.injection_db_path, "-wal"),
            with_suffix(&self.injection_db_path, "-shm"),
            Self::marker_for(&self.injection_db_path),
        ] {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(DbCommandError::new(
                        "DB_OPEN_FAILED",
                        format!(
                            "cannot reset injection database {}: {error}",
                            path.display()
                        ),
                        true,
                        correlation_id,
                    ))
                }
            }
        }
        *self
            .injection_last_code
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = None;
        Ok(())
    }

    /// Open the main database only when the persistent idempotency table exists.
    fn open_idempotency_db(&self) -> Option<Db> {
        if !self.db_path.exists() || Self::is_marked_unstartable_at(&self.db_path) {
            return None;
        }
        let db = Db::open(&DbConfig::new(self.db_path.clone())).ok()?;
        if idempotency_table_exists(&db).unwrap_or(false) {
            Some(db)
        } else {
            None
        }
    }

    fn idempotency_check(
        &self,
        db: Option<&Db>,
        key: &str,
        hash: &str,
        correlation_id: &str,
    ) -> Result<IdempotencyCheck, DbCommandError> {
        if let Some(db) = db {
            let row = read_idempotency_row(db, key)
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            let Some(row) = row else {
                return Ok(IdempotencyCheck::Proceed);
            };
            return self.decide(row, hash, correlation_id);
        }
        let mut session = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let Some(entry) = session.get(key).cloned() else {
            return Ok(IdempotencyCheck::Proceed);
        };
        match entry.state.as_str() {
            STATE_COMPLETED | STATE_FAILED => match entry.response_json {
                Some(response) if entry.request_hash == hash => {
                    Ok(IdempotencyCheck::Replay(response))
                }
                None if entry.request_hash == hash => Ok(IdempotencyCheck::Proceed),
                Some(_) | None => Ok(IdempotencyCheck::Conflict(DbCommandError::conflict(
                    "same idempotency_key was used with a different request body",
                    false,
                    correlation_id,
                ))),
            },
            STATE_PROCESSING => {
                if now_ms().saturating_sub(entry.updated_at_ms) > IDEMPOTENCY_IN_PROGRESS_TTL_MS {
                    session.remove(key);
                    Ok(IdempotencyCheck::Proceed)
                } else {
                    Ok(IdempotencyCheck::Conflict(DbCommandError::conflict(
                        "the same idempotency_key is still processing",
                        true,
                        correlation_id,
                    )))
                }
            }
            _ => {
                session.remove(key);
                Ok(IdempotencyCheck::Proceed)
            }
        }
    }

    fn decide(
        &self,
        row: StoredIdempotency,
        hash: &str,
        correlation_id: &str,
    ) -> Result<IdempotencyCheck, DbCommandError> {
        if row.request_hash != hash {
            return Ok(IdempotencyCheck::Conflict(DbCommandError::conflict(
                "same idempotency_key was used with a different request body",
                false,
                correlation_id,
            )));
        }
        match row.state.as_str() {
            STATE_COMPLETED | STATE_FAILED => match row.response_json {
                Some(response) => Ok(IdempotencyCheck::Replay(response)),
                None => Ok(IdempotencyCheck::Proceed),
            },
            STATE_PROCESSING => {
                if row.is_stale(now_ms()) {
                    Ok(IdempotencyCheck::Proceed)
                } else {
                    Ok(IdempotencyCheck::Conflict(DbCommandError::conflict(
                        "the same idempotency_key is still processing",
                        true,
                        correlation_id,
                    )))
                }
            }
            _ => Ok(IdempotencyCheck::Proceed),
        }
    }

    fn idempotency_begin(
        &self,
        db: Option<&Db>,
        key: &str,
        command: &str,
        hash: &str,
        correlation_id: &str,
    ) -> Result<(), DbCommandError> {
        if let Some(db) = db {
            return begin_persistent(db, key, command, hash)
                .map_err(|error| DbCommandError::from_db(error, correlation_id));
        }
        let mut session = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        session.insert(
            key.to_string(),
            SessionEntry {
                request_hash: hash.to_string(),
                response_json: None,
                state: STATE_PROCESSING.to_string(),
                updated_at_ms: now_ms(),
            },
        );
        Ok(())
    }

    fn idempotency_finish<T: Serialize>(
        &self,
        db: Option<&Db>,
        key: &str,
        command: &str,
        hash: &str,
        result: &T,
        correlation_id: &str,
    ) -> Result<(), DbCommandError> {
        let response = serde_json::to_string(result).map_err(|error| {
            DbCommandError::new(
                "IPC_ERROR",
                format!("cannot serialise the command result: {error}"),
                true,
                correlation_id,
            )
        })?;
        self.write_idempotency(
            db,
            key,
            command,
            hash,
            &response,
            STATE_COMPLETED,
            correlation_id,
        )
    }

    // The audit fields are passed explicitly (rather than hidden in a struct) so
    // every caller has to decide what a failure line carries.
    #[allow(clippy::too_many_arguments)]
    fn finish_error(
        &self,
        db: Option<&Db>,
        key: &str,
        command: &str,
        hash: &str,
        error: DbError,
        correlation_id: &str,
        audit: Option<&str>,
    ) -> DbCommandError {
        let command_error = DbCommandError::from_db(error, correlation_id);
        let stored = serde_json::json!({
            "code": command_error.code,
            "message": command_error.message,
            "retryable": command_error.retryable,
        })
        .to_string();
        // A failure to record the failure must not replace the original stable
        // code the caller branches on.
        let _ = self.write_idempotency(
            db,
            key,
            command,
            hash,
            &stored,
            STATE_FAILED,
            correlation_id,
        );
        let line = match audit {
            Some(fields) => format!(
                "[maestro-daemon] command={command} outcome=error code={} correlation_id={} {fields}",
                command_error.code, command_error.correlation_id
            ),
            None => format!(
                "[maestro-daemon] command={command} outcome=error code={} correlation_id={}",
                command_error.code, command_error.correlation_id
            ),
        };
        log(&line);
        command_error
    }

    #[allow(clippy::too_many_arguments)]
    fn write_idempotency(
        &self,
        db: Option<&Db>,
        key: &str,
        command: &str,
        hash: &str,
        response: &str,
        state: &str,
        correlation_id: &str,
    ) -> Result<(), DbCommandError> {
        if let Some(db) = db {
            return finish_persistent(db, key, command, hash, response, state)
                .map_err(|error| DbCommandError::from_db(error, correlation_id));
        }
        let mut session = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let entry = session.entry(key.to_string()).or_insert(SessionEntry {
            request_hash: hash.to_string(),
            response_json: None,
            state: STATE_PROCESSING.to_string(),
            updated_at_ms: now_ms(),
        });
        entry.response_json = Some(response.to_string());
        entry.state = state.to_string();
        entry.updated_at_ms = now_ms();
        Ok(())
    }
}

/// Outcome of the idempotency pre-check.
enum IdempotencyCheck {
    Proceed,
    Replay(String),
    Conflict(DbCommandError),
}

#[derive(Debug, Clone)]
pub(crate) struct StoredIdempotency {
    pub(crate) request_hash: String,
    pub(crate) response_json: Option<String>,
    pub(crate) state: String,
    pub(crate) updated_at: String,
}

impl StoredIdempotency {
    pub(crate) fn is_stale(&self, now: u64) -> bool {
        let cutoff = rfc3339_from_ms(now.saturating_sub(IDEMPOTENCY_IN_PROGRESS_TTL_MS));
        self.updated_at.as_str() < cutoff.as_str()
    }
}

fn probe_state_at(path: &Path) -> &'static str {
    if !path.exists() {
        return NOT_INITIALIZED;
    }
    if DbRuntime::is_marked_unstartable_at(path) {
        return UNSTARTABLE;
    }
    match Db::open(&DbConfig::new(path.to_path_buf())) {
        Err(error) if error.code() == DbErrorCode::Unstartable => UNSTARTABLE,
        Err(_) => ERROR,
        Ok(db) => match db.schema_version() {
            Err(_) => ERROR,
            Ok(None) => {
                if db.has_user_tables().unwrap_or(false) {
                    // Tables without a schema version is not a state any published
                    // migration chain produces, so it is reported as an error.
                    ERROR
                } else {
                    NOT_INITIALIZED
                }
            }
            Ok(Some(version)) if version == latest_published_version() => READY,
            Ok(Some(_)) => MIGRATION_REQUIRED,
        },
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

fn marker_error_code(marker: &Path) -> Option<String> {
    let text = std::fs::read_to_string(marker).ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix("code=").map(str::trim))
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn table_exists(db: &Db, name: &str) -> Result<bool, DbError> {
    db.with(|connection| {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [name],
                |row| row.get(0),
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::OpenFailed, "inspect sqlite_master", error)
            })?;
        Ok(count > 0)
    })
}

fn idempotency_table_exists(db: &Db) -> Result<bool, DbError> {
    table_exists(db, "command_idempotency")
}

/// Read 005's migration ledger (read-only; the runner remains the authority).
fn read_ledger(db: &Db) -> Result<BTreeMap<u32, String>, DbError> {
    db.with(|connection| {
        let mut ledger = BTreeMap::new();
        let schema_meta: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'schema_meta'",
                [],
                |row| row.get(0),
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::OpenFailed, "inspect schema_meta", error)
            })?;
        if schema_meta == 0 {
            return Ok(ledger);
        }
        let mut statement = connection
            .prepare("SELECT key, value FROM schema_meta WHERE key LIKE 'migration.%.sha256'")
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::PostCheckFailed, "read migration ledger", error)
            })?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::PostCheckFailed, "read migration ledger", error)
            })?;
        for row in rows {
            let (key, value) = row.map_err(|error| {
                DbError::sqlite(DbErrorCode::PostCheckFailed, "read migration ledger", error)
            })?;
            let version = key
                .strip_prefix("migration.")
                .and_then(|rest| rest.strip_suffix(".sha256"))
                .and_then(|digits| digits.parse::<u32>().ok());
            if let Some(version) = version {
                ledger.insert(version, value);
            }
        }
        Ok(ledger)
    })
}

/// Read-only projection of the migration plan used by `db.getStatus`.
///
/// The authoritative plan lives in 005's private `plan()`. This projection is
/// display-only (it never mutates or decides an apply), and it is kept honest by
/// a test that compares it with the real `MigrationReport` of a real migration.
fn describe_migrations(
    db: &Db,
    migrations_dir: &Path,
) -> Result<(Vec<DbMigrationInfo>, Vec<DbWaivedInfo>), DbError> {
    let files = load_migrations(migrations_dir)?;
    let ledger = read_ledger(db)?;
    let current = db.schema_version()?;
    let fresh = !db.has_user_tables()?;
    let mut applied = Vec::new();
    let mut waived = Vec::new();
    let mut projected = current.clone();
    for file in &files {
        if let Some(checksum) = ledger.get(&file.version) {
            applied.push(DbMigrationInfo {
                version: file.version,
                file_name: file.file_name.clone(),
                checksum: checksum.clone(),
            });
            continue;
        }
        let applies = match &file.applies_from {
            None => fresh,
            Some(from) => projected.as_deref() == Some(from.as_str()),
        };
        if applies {
            projected = Some(file.target_version.clone());
        } else {
            let reason = match &file.applies_from {
                None => "bootstrap migration applies only to an empty database".to_string(),
                Some(from) => format!(
                    "upgrades from {from} but the database is at {}",
                    projected.as_deref().unwrap_or("no schema version")
                ),
            };
            waived.push(DbWaivedInfo {
                version: file.version,
                file_name: file.file_name.clone(),
                reason,
            });
        }
    }
    Ok((applied, waived))
}

pub(crate) fn read_idempotency_row(
    db: &Db,
    key: &str,
) -> Result<Option<StoredIdempotency>, DbError> {
    db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT request_hash, response_json, state, updated_at \
                 FROM command_idempotency WHERE idempotency_key = ?1",
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::LockPoisoned, "read idempotency row", error)
            })?;
        let mut rows = statement.query([key]).map_err(|error| {
            DbError::sqlite(DbErrorCode::LockPoisoned, "read idempotency row", error)
        })?;
        let Some(row) = rows.next().map_err(|error| {
            DbError::sqlite(DbErrorCode::LockPoisoned, "read idempotency row", error)
        })?
        else {
            return Ok(None);
        };
        Ok(Some(StoredIdempotency {
            request_hash: row.get(0).map_err(|error| {
                DbError::sqlite(DbErrorCode::LockPoisoned, "read idempotency row", error)
            })?,
            response_json: row.get(1).map_err(|error| {
                DbError::sqlite(DbErrorCode::LockPoisoned, "read idempotency row", error)
            })?,
            state: row.get(2).map_err(|error| {
                DbError::sqlite(DbErrorCode::LockPoisoned, "read idempotency row", error)
            })?,
            updated_at: row.get(3).map_err(|error| {
                DbError::sqlite(DbErrorCode::LockPoisoned, "read idempotency row", error)
            })?,
        }))
    })
}

/// I2-T01: fail-closed validation of a workflow/node required role version
/// (`workflow_nodes.required_role_version_id`).
///
/// Empty, unknown and non-published role versions (or versions whose parent role
/// definition is not published) are rejected with a diagnostic error instead of
/// being persisted as a blocked node. This complements the live subset triggers
/// on `team_member_role_qualifications`, `node_executor_mappings`,
/// `task_assignments` and `development_task_claims`.
pub(crate) fn validate_published_role_version(
    db: &Db,
    role_version_id: &str,
    correlation_id: &str,
) -> Result<(), DbCommandError> {
    if role_version_id.trim().is_empty() {
        return Err(DbCommandError::invalid(
            "required_role_version_id must not be empty",
            correlation_id,
        ));
    }
    let published = db
        .with(|connection| {
            connection
                .query_row(
                    "SELECT 1 FROM role_versions rv \
                     JOIN role_definitions rd ON rd.role_id = rv.role_id \
                     WHERE rv.role_version_id = ?1 AND rv.status = 'published' \
                     AND rd.status = 'published'",
                    params![role_version_id],
                    |_| Ok(()),
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::EventReadFailed,
                        "validate published role version",
                        error,
                    )
                })
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?
        .is_some();
    if !published {
        return Err(DbCommandError::invalid(
            format!("required_role_version_id is not a published role version: {role_version_id}"),
            correlation_id,
        ));
    }
    Ok(())
}

pub(crate) fn begin_persistent(
    db: &Db,
    key: &str,
    command: &str,
    hash: &str,
) -> Result<(), DbError> {
    let now = rfc3339_from_ms(now_ms());
    db.with(|connection| {
        connection
            .execute(
                "INSERT INTO command_idempotency \
                 (idempotency_key, command_name, request_hash, response_json, state, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, NULL, 'processing', ?4, ?4) \
                 ON CONFLICT(idempotency_key) DO UPDATE SET \
                   command_name = excluded.command_name, \
                   request_hash = excluded.request_hash, \
                   response_json = NULL, \
                   state = 'processing', \
                   updated_at = excluded.updated_at",
                [key, command, hash, now.as_str()],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::LockPoisoned, "begin idempotency row", error)
            })?;
        Ok(())
    })
}

pub(crate) fn finish_persistent(
    db: &Db,
    key: &str,
    command: &str,
    hash: &str,
    response: &str,
    state: &str,
) -> Result<(), DbError> {
    let now = rfc3339_from_ms(now_ms());
    db.with(|connection| {
        connection
            .execute(
                "INSERT INTO command_idempotency \
                 (idempotency_key, command_name, request_hash, response_json, state, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) \
                 ON CONFLICT(idempotency_key) DO UPDATE SET \
                   command_name = excluded.command_name, \
                   request_hash = excluded.request_hash, \
                   response_json = excluded.response_json, \
                   state = excluded.state, \
                   updated_at = excluded.updated_at",
                [key, command, hash, response, state, now.as_str()],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::OpenFailed, "finish idempotency row", error)
            })?;
        Ok(())
    })
}

/// Recover the stable error recorded for a failed operation, if the stored
/// response is one. A successful result never carries a `code` field.
pub(crate) fn replay_error(response: &str, correlation_id: &str) -> Option<DbCommandError> {
    let value: Value = serde_json::from_str(response).ok()?;
    let code = value.get("code")?.as_str()?;
    Some(DbCommandError {
        code: code.to_string(),
        message: value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("replayed failure")
            .to_string(),
        retryable: value
            .get("retryable")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        correlation_id: correlation_id.to_string(),
    })
}

/// `{method}|{target_scope}|{client_key}` — the table PK is global, so the
/// namespace prevents two methods (or two databases) from overwriting each other.
pub(crate) fn scoped_idempotency_key(method: &str, scope: &str, client_key: &str) -> String {
    format!("{method}|{scope}|{client_key}")
}

/// First 16 hex chars of SHA-256 over the canonical database path.
///
/// Deliberately lexical: `canonicalize` returns a different form before and
/// after the file exists (and a `\\?\` prefix on Windows), which would give the
/// injection scratch database a different idempotency namespace on its second
/// use. Making it absolute and resolving `.`/`..` is stable either way.
pub(crate) fn target_scope_for_path(path: &Path) -> String {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let digest = sha256_hex(normalized_path(&absolute).to_string_lossy().as_bytes());
    digest[..16].to_string()
}

fn normalized_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// SHA-256 of the canonical JSON of the request params (minus idempotency_key).
pub(crate) fn request_hash(params: Value) -> String {
    sha256_hex(canonical_json(&params).as_bytes())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Deterministic JSON rendering: object keys are sorted at every level.
fn canonical_json(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let inner = keys
                .iter()
                .map(|key| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(key).unwrap_or_default(),
                        canonical_json(&map[*key])
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("{{{inner}}}")
        }
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(canonical_json)
                .collect::<Vec<_>>()
                .join(",")
        ),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A real, uniquely named directory removed on drop (and on panic).
    struct TempRoot {
        path: PathBuf,
    }

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or(0);
            let path = std::env::temp_dir().join(format!(
                "maestro-016-db-{tag}-{}-{nanos}-{unique}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp root");
            Self { path }
        }

        fn runtime(&self) -> DbRuntime {
            DbRuntime::new(&self.path)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn cid(tag: &str) -> String {
        format!("cid-016-{tag}-00000001")
    }

    fn migrated(root: &TempRoot) -> DbRuntime {
        let runtime = root.runtime();
        let result = runtime
            .migrate(&cid("setup"), "setup-key", "none")
            .expect("setup migration");
        assert_eq!(result.state, "MIGRATED");
        runtime
    }

    fn backup(runtime: &DbRuntime, key: &str) -> DbBackupResult {
        runtime
            .backup(&cid("backup"), key)
            .expect("real backup must succeed")
    }

    // ------------------------------------------------------------------
    // S2-I — built-in jobs seed (10 jobs, 7 verbatim sections each)
    // ------------------------------------------------------------------

    fn builtin_jobs() -> Vec<BuiltinJob> {
        serde_json::from_str(BUILTIN_JOBS_JSON).expect("built-in jobs JSON must parse")
    }

    fn open_main_db(root: &TempRoot) -> Db {
        Db::open(&DbConfig::new(root.path.join("maestro.db"))).expect("open main db")
    }

    fn count_rows(connection: &rusqlite::Connection, sql: &str) -> i64 {
        connection.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    /// name, description, responsibility, capability_requirements_json,
    /// skills_json, prompt, execution_rules, skill_catalog, builtin_key,
    /// version_no (as text), status — for the latest version of a built-in role.
    fn builtin_version_columns(connection: &rusqlite::Connection, job_key: &str) -> Vec<String> {
        let mut statement = connection
            .prepare(
                "SELECT rd.name, rv.description, rv.responsibility, \
                        rv.capability_requirements_json, rv.skills_json, rv.prompt, \
                        rv.execution_rules, rv.skill_catalog, COALESCE(rv.builtin_key, ''), \
                        CAST(rv.version_no AS TEXT), rv.status \
                 FROM role_definitions rd \
                 JOIN role_versions rv ON rv.role_id = rd.role_id \
                 WHERE rd.role_id = ?1 ORDER BY rv.version_no DESC LIMIT 1",
            )
            .unwrap();
        statement
            .query_row(params![builtin_role_id(job_key)], |row| {
                (0..11)
                    .map(|index| row.get::<_, String>(index))
                    .collect::<Result<Vec<String>, _>>()
            })
            .unwrap()
    }

    fn assert_builtin_version_fields(job: &BuiltinJob, columns: &[String]) {
        assert_eq!(columns.len(), 11);
        for column in columns {
            assert!(
                !column.trim().is_empty(),
                "empty mapped field for {}",
                job.job_key
            );
        }
        assert_eq!(columns[0], job.name);
        assert_eq!(columns[1], job.definition);
        assert_eq!(columns[2], job.responsibility);
        assert_eq!(columns[5], job.prompt);
        assert_eq!(columns[6], job.execution_rules);
        assert_eq!(columns[7], job.skill_catalog);
        assert_eq!(columns[8], job.job_key);
        assert_eq!(columns[10], "published");
        let capabilities: Value =
            serde_json::from_str(&columns[3]).expect("capabilities JSON array");
        let skills: Value = serde_json::from_str(&columns[4]).expect("skills JSON array");
        assert_eq!(capabilities.as_array().map(Vec::len), Some(6));
        assert!(skills.as_array().map(Vec::len).unwrap_or(0) >= 7);
    }

    #[test]
    fn s2_i_seed_first_run_inserts_ten_roles_and_versions() {
        let root = TempRoot::new("builtin-seed-first");
        let runtime = migrated(&root);
        assert_eq!(runtime.probe_state(), "READY");
        let jobs = builtin_jobs();
        assert_eq!(jobs.len(), 10);
        let db = open_main_db(&root);
        db.with(|connection| {
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_definitions"),
                10
            );
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_versions"),
                10
            );
            assert_eq!(
                count_rows(
                    connection,
                    "SELECT COUNT(*) FROM role_versions WHERE builtin_key IS NOT NULL"
                ),
                10
            );
            for job in &jobs {
                let columns = builtin_version_columns(connection, &job.job_key);
                assert_builtin_version_fields(job, &columns);
                assert_eq!(columns[9], "1");
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn s2_i_seed_second_run_is_idempotent() {
        let root = TempRoot::new("builtin-seed-repeat");
        let runtime = migrated(&root);
        let repeated = runtime
            .migrate(&cid("seed-repeat"), "seed-repeat-key", "none")
            .expect("second migrate must succeed");
        assert_eq!(repeated.state, "NOOP");
        let db = open_main_db(&root);
        db.with(|connection| {
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_definitions"),
                10
            );
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_versions"),
                10
            );
            assert_eq!(
                count_rows(
                    connection,
                    "SELECT COUNT(DISTINCT builtin_key) FROM role_versions"
                ),
                10
            );
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn s2_i_seed_recovers_deleted_builtin_role_as_a_new_version() {
        let root = TempRoot::new("builtin-seed-recover");
        let runtime = migrated(&root);
        let original_prompt = builtin_jobs()[0].prompt.clone();
        let db = open_main_db(&root);
        // Simulate an accidental deletion of the role definition while keeping
        // the historical version rows (FK disabled only for this simulation).
        db.with_mut(|connection| {
            connection
                .execute_batch("PRAGMA foreign_keys = OFF;")
                .expect("disable fk for deletion simulation");
            connection
                .execute(
                    "DELETE FROM role_definitions WHERE role_id = ?1",
                    params![builtin_role_id("product_manager")],
                )
                .expect("delete built-in role definition");
            connection
                .execute_batch("PRAGMA foreign_keys = ON;")
                .expect("restore fk");
            Ok(())
        })
        .unwrap();
        drop(db);

        let recovered = runtime
            .migrate(&cid("seed-recover"), "seed-recover-key", "none")
            .expect("recovery migrate must succeed");
        assert_eq!(recovered.state, "NOOP");
        let db = open_main_db(&root);
        db.with(|connection| {
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_definitions"),
                10
            );
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_versions"),
                11
            );
            let (v1_prompt, v2_prompt): (String, String) = {
                let mut statement = connection
                    .prepare(
                        "SELECT prompt FROM role_versions WHERE role_id = ?1 AND version_no = ?2",
                    )
                    .unwrap();
                let first = statement
                    .query_row(params![builtin_role_id("product_manager"), 1], |row| {
                        row.get(0)
                    })
                    .unwrap();
                let second = statement
                    .query_row(params![builtin_role_id("product_manager"), 2], |row| {
                        row.get(0)
                    })
                    .unwrap();
                (first, second)
            };
            assert_eq!(v1_prompt, original_prompt);
            assert_eq!(v2_prompt, original_prompt);
            let columns = builtin_version_columns(connection, "product_manager");
            assert_eq!(columns[9], "2");
            assert_builtin_version_fields(&builtin_jobs()[0], &columns);
            let current: String = connection
                .query_row(
                    "SELECT current_version_id FROM role_definitions WHERE role_id = ?1",
                    params![builtin_role_id("product_manager")],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(current, "builtin:product_manager:v2");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn s2_i_legacy_1_4_database_upgrades_and_seeds_without_touching_user_data() {
        let root = TempRoot::new("builtin-seed-legacy");
        let runtime = root.runtime();
        let legacy_dir = root.path.join("legacy-migrations");
        std::fs::create_dir_all(&legacy_dir).expect("create legacy migrations dir");
        for &(file_name, sql) in &PUBLISHED_MIGRATION_FILES {
            if ["0001_", "0003_", "0004_"]
                .iter()
                .any(|prefix| file_name.starts_with(prefix))
            {
                std::fs::write(legacy_dir.join(file_name), sql).unwrap();
            }
        }
        let legacy_db = open_main_db(&root);
        let legacy_store = BackupStore::new(root.path.join("backups")).unwrap();
        let legacy_report = MigrationRunner::new(&legacy_db, &legacy_dir)
            .with_backups(legacy_store)
            .migrate(Some("1.4.0"))
            .expect("build 1.4.0 legacy database");
        assert_eq!(legacy_report.schema_version.as_deref(), Some("1.4.0"));
        legacy_db
            .with_mut(|connection| {
                let tx = connection.transaction().unwrap();
                let now = rfc3339_from_ms(now_ms());
                tx.execute(
                    "INSERT INTO role_definitions (role_id, name, status, created_at, updated_at) \
                     VALUES ('role-user-legacy', 'User Legacy Role', 'published', ?1, ?1)",
                    params![now],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO role_versions \
                     (role_version_id, role_id, version_no, description, status, created_at, published_at) \
                     VALUES ('role-user-legacy:v1', 'role-user-legacy', 1, 'legacy user data', 'published', ?1, ?1)",
                    params![now],
                )
                .unwrap();
                tx.commit().unwrap();
                Ok(())
            })
            .unwrap();
        drop(legacy_db);

        let upgraded = runtime
            .migrate(&cid("seed-legacy"), "seed-legacy-key", "none")
            .expect("upgrade 1.4.0 -> 1.6.0 with built-in seed");
        assert_eq!(upgraded.state, "MIGRATED");
        assert_eq!(upgraded.schema_version.as_deref(), Some("1.8.0"));
        assert_eq!(upgraded.applied_count, 4);

        let db = open_main_db(&root);
        db.with(|connection| {
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_definitions"),
                11
            );
            assert_eq!(
                count_rows(connection, "SELECT COUNT(*) FROM role_versions"),
                11
            );
            let user_description: String = connection
                .query_row(
                    "SELECT description FROM role_versions WHERE role_id = 'role-user-legacy'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(user_description, "legacy user data");
            let user_key: Option<String> = connection
                .query_row(
                    "SELECT builtin_key FROM role_versions WHERE role_id = 'role-user-legacy'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(user_key, None);
            for job in builtin_jobs() {
                assert_builtin_version_fields(
                    &job,
                    &builtin_version_columns(connection, &job.job_key),
                );
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn s2_i_a_1_4_database_with_a_dangling_reference_still_upgrades() {
        // Reproduces the real install of 2026-12-23: one hand-inserted
        // `cli_installations` row pointing at a `cli_scan_runs` row that never
        // existed. With an absolute post-check this database could never upgrade
        // again; the command must reach MIGRATED and the pre-existing reference
        // must survive untouched.
        let root = TempRoot::new("fk-baseline-legacy");
        let runtime = root.runtime();
        let legacy_dir = root.path.join("legacy-migrations");
        std::fs::create_dir_all(&legacy_dir).expect("create legacy migrations dir");
        for &(file_name, sql) in &PUBLISHED_MIGRATION_FILES {
            if ["0001_", "0003_", "0004_"]
                .iter()
                .any(|prefix| file_name.starts_with(prefix))
            {
                std::fs::write(legacy_dir.join(file_name), sql).unwrap();
            }
        }
        let legacy_db = open_main_db(&root);
        let legacy_store = BackupStore::new(root.path.join("backups")).unwrap();
        let legacy_report = MigrationRunner::new(&legacy_db, &legacy_dir)
            .with_backups(legacy_store)
            .migrate(Some("1.4.0"))
            .expect("build 1.4.0 legacy database");
        assert_eq!(legacy_report.schema_version.as_deref(), Some("1.4.0"));
        legacy_db
            .with_mut(|connection| {
                // Enforcement has to be OFF to create the damage; a PRAGMA issued
                // inside a transaction is a silent no-op, hence the autocommit
                // batch before BEGIN.
                connection
                    .execute_batch("PRAGMA foreign_keys = OFF;")
                    .unwrap();
                let tx = connection.transaction().unwrap();
                let now = rfc3339_from_ms(now_ms());
                tx.execute(
                    "INSERT INTO cli_installations \
                     (installation_id, cli_kind, display_name, executable_path, fingerprint, \
                      source, last_scan_id, created_at, updated_at) \
                     VALUES ('cli-legacy-dangling', 'codebuddy', 'Legacy', '/tmp/legacy', \
                             'fp-legacy', 'manual', 'scan-never-existed', ?1, ?1)",
                    params![now],
                )
                .unwrap();
                tx.commit().unwrap();
                Ok(())
            })
            .unwrap();
        assert_eq!(legacy_db.foreign_key_violations().expect("fk"), 1);
        drop(legacy_db);

        let upgraded = runtime
            .migrate(&cid("fk-baseline"), "fk-baseline-key", "none")
            .expect("a pre-existing dangling reference must not block the upgrade");
        assert_eq!(upgraded.state, "MIGRATED");
        // The chain head moves with every migration; the point here is that this
        // database reaches it instead of stalling on its old damage.
        assert_eq!(
            upgraded.schema_version.as_deref(),
            Some(env!("MAESTRO_DB_SCHEMA_VERSION"))
        );
        // At least 0005: whatever the chain holds above 1.4.0 must all apply.
        assert!(
            upgraded.applied_count >= 1,
            "a dirty 1.4.0 database must apply the rest of the chain, got {}",
            upgraded.applied_count
        );

        // Tolerated, not repaired: the row and its dangling pointer are still
        // exactly what the operator will need to fix, and the database opens.
        let db = open_main_db(&root);
        assert_eq!(db.foreign_key_violations().expect("fk"), 1);
        let dangling: String = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT last_scan_id FROM cli_installations \
                         WHERE installation_id = 'cli-legacy-dangling'",
                        [],
                        |row| row.get(0),
                    )
                    .map_err(|error| DbError::sqlite(DbErrorCode::PostCheckFailed, "read", error))
            })
            .unwrap();
        assert_eq!(dangling, "scan-never-existed");
        assert!(!db.is_marked_unstartable());
    }

    // ------------------------------------------------------------------
    // TC-035 — real migration / backup / restore
    // ------------------------------------------------------------------

    #[test]
    fn tc035_fresh_database_migrates_to_1_5_0_through_the_real_runner() {
        let root = TempRoot::new("fresh");
        let runtime = root.runtime();
        assert_eq!(runtime.probe_state(), "NOT_INITIALIZED");
        assert_eq!(
            runtime.get_status(&cid("empty")).db_state,
            "NOT_INITIALIZED"
        );

        let result = runtime
            .migrate(&cid("migrate"), "migrate-key-1", "none")
            .expect("migrate");

        assert_eq!(result.state, "MIGRATED");
        assert_eq!(result.target, "MAIN");
        assert_eq!(result.schema_version.as_deref(), Some("1.8.0"));
        assert_eq!(result.applied_count, 7);
        assert_eq!(result.waived_count, 1);
        assert_eq!(
            result
                .applied_migrations
                .iter()
                .map(|migration| migration.version)
                .collect::<Vec<_>>(),
            vec![1, 3, 4, 5, 6, 7, 8]
        );
        assert_eq!(
            result
                .waived_migrations
                .iter()
                .map(|migration| migration.version)
                .collect::<Vec<_>>(),
            vec![2]
        );
        assert_eq!(result.correlation_id, cid("migrate"));
        assert!(!result.replayed);

        // The real files exist: database, all four migrations embedded from the
        // repository bytes, and the backup directory created by a real store.
        assert!(runtime.db_path.exists());
        assert!(runtime.db_path.metadata().expect("db metadata").len() > 0);
        for (name, _) in PUBLISHED_MIGRATION_FILES {
            assert!(
                runtime.migrations_dir.join(name).exists(),
                "migration {name} must be written"
            );
        }

        // The database itself reports the frozen schema version and integrity.
        let db = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        assert_eq!(
            db.schema_version().expect("version").as_deref(),
            Some("1.8.0")
        );
        assert_eq!(db.foreign_key_violations().expect("fk check"), 0);
        assert!(db
            .table_names()
            .expect("tables")
            .contains(&"command_idempotency".to_string()));

        assert_eq!(runtime.probe_state(), "READY");
        let status = runtime.get_status(&cid("status"));
        assert_eq!(status.db_state, "READY");
        assert_eq!(status.schema_version.as_deref(), Some("1.8.0"));
        assert_eq!(status.idempotency_scope, "persistent");
        // The status projection and the real migration report agree on which
        // migrations were applied and which were waived. The *reason* text is
        // allowed to differ: the report describes the mid-chain projection of
        // that run, the status describes the final database.
        assert_eq!(status.applied_migrations, result.applied_migrations);
        assert_eq!(
            status
                .waived_migrations
                .iter()
                .map(|migration| (migration.version, migration.file_name.clone()))
                .collect::<Vec<_>>(),
            result
                .waived_migrations
                .iter()
                .map(|migration| (migration.version, migration.file_name.clone()))
                .collect::<Vec<_>>()
        );
        assert!(status
            .waived_migrations
            .iter()
            .all(|migration| !migration.reason.is_empty()));
        assert!(status.backups.is_empty());
        assert_eq!(status.backup_count, 0);
        assert_eq!(status.injection.db_state, "NOT_INITIALIZED");
        assert!(!status.unstartable);
    }

    #[test]
    fn tc035_repeat_migrate_is_a_noop_and_a_same_key_replay_is_side_effect_free() {
        let root = TempRoot::new("noop");
        let runtime = migrated(&root);
        let ledger_before = ledger_rows(&runtime);

        let noop = runtime
            .migrate(&cid("noop"), "noop-key", "none")
            .expect("second migrate");
        assert_eq!(noop.state, "NOOP");
        assert_eq!(noop.applied_count, 0);
        assert_eq!(noop.waived_count, 1);
        assert_eq!(noop.schema_version.as_deref(), Some("1.8.0"));
        assert_eq!(ledger_rows(&runtime), ledger_before);

        // Same key, same body: the recorded NOOP result is replayed with a new
        // correlation id and no new ledger row.
        let replay = runtime
            .migrate(&cid("noop-replay"), "noop-key", "none")
            .expect("replay");
        assert_eq!(replay.state, "IDEMPOTENT_REPLAY");
        assert!(replay.replayed);
        assert_eq!(replay.applied_count, 0);
        assert_eq!(replay.schema_version.as_deref(), Some("1.8.0"));
        assert_eq!(replay.correlation_id, cid("noop-replay"));
        assert_eq!(ledger_rows(&runtime), ledger_before);
    }

    #[test]
    fn tc035_backup_and_restore_use_real_files_and_a_real_pre_restore_snapshot() {
        let root = TempRoot::new("backup-restore");
        let runtime = migrated(&root);

        let first = backup(&runtime, "backup-key-1");
        assert_eq!(first.state, "BACKED_UP");
        assert!(!first.replayed);
        let snapshot = PathBuf::from(&first.snapshot_path);
        let metadata = PathBuf::from(&first.metadata_path);
        assert!(snapshot.exists(), "snapshot file must exist");
        assert!(metadata.exists(), "metadata file must exist");
        let bytes = std::fs::read(&snapshot).expect("read snapshot");
        assert_eq!(sha256_hex(&bytes), first.snapshot_sha256);
        assert_eq!(bytes.len() as u64, first.snapshot_bytes);
        assert_eq!(first.schema_version.as_deref(), Some("1.8.0"));
        // The public 005 seam loads the snapshot back, checksum included.
        let id = BackupId::new(first.backup_id.clone()).expect("backup id");
        BackupStore::new(&runtime.backup_dir)
            .expect("store")
            .load(&id)
            .expect("005 load must accept the snapshot");

        let restored = runtime
            .restore(
                &cid("restore"),
                "restore-key-1",
                &first.backup_id,
                "1.8.0",
                true,
            )
            .expect("restore");
        assert_eq!(restored.state, "RESTORED");
        assert_eq!(restored.restored_backup_id, first.backup_id);
        assert!(!restored.pre_restore_backup_id.is_empty());
        assert_eq!(restored.schema_version.as_deref(), Some("1.8.0"));
        assert_eq!(restored.restored_snapshot_sha256, first.snapshot_sha256);
        assert_eq!(restored.correlation_id, cid("restore"));

        // The automatic safety snapshot is a real file on disk.
        let pre = BackupId::new(restored.pre_restore_backup_id.clone()).expect("pre id");
        let pre_record = BackupStore::new(&runtime.backup_dir)
            .expect("store")
            .load(&pre)
            .expect("pre-restore snapshot must load");
        assert!(pre_record.snapshot_path.exists());

        // B1 was not deleted or overwritten by the restore.
        assert_eq!(
            std::fs::read(&snapshot).expect("snapshot after restore"),
            bytes
        );

        // The restored live database is back at 1.5.0.
        let db = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        assert_eq!(
            db.schema_version().expect("version").as_deref(),
            Some("1.8.0")
        );
        assert_eq!(runtime.get_status(&cid("status")).backup_count, 2);
    }

    #[test]
    fn tc035_missing_backup_version_mismatch_and_missing_confirm_leave_no_side_effects() {
        let root = TempRoot::new("restore-negative");
        let runtime = migrated(&root);
        let first = backup(&runtime, "backup-key-neg");
        let count_before = runtime.get_status(&cid("before")).backup_count;
        assert_eq!(count_before, 1);

        let missing = runtime
            .restore(
                &cid("missing"),
                "r-missing",
                "backup-does-not-exist",
                "1.4.0",
                true,
            )
            .expect_err("missing backup must fail");
        assert_eq!(missing.code, "DB_BACKUP_NOT_FOUND");
        assert!(!missing.retryable);
        assert_eq!(missing.correlation_id, cid("missing"));

        let mismatch = runtime
            .restore(
                &cid("mismatch"),
                "r-mismatch",
                &first.backup_id,
                "1.2.0",
                true,
            )
            .expect_err("version mismatch must fail");
        assert_eq!(mismatch.code, "DB_RESTORE_VERSION_MISMATCH");
        assert!(!mismatch.retryable);
        // The version binding is checked before 005 takes a safety snapshot.
        assert_eq!(runtime.get_status(&cid("after")).backup_count, count_before);

        let no_confirm = runtime
            .restore(
                &cid("no-confirm"),
                "r-noconfirm",
                &first.backup_id,
                "1.4.0",
                false,
            )
            .expect_err("confirm=false must be rejected");
        assert_eq!(no_confirm.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(
            runtime.get_status(&cid("after2")).backup_count,
            count_before
        );

        let hostile = runtime
            .restore(&cid("hostile"), "r-hostile", "../../escape", "1.4.0", true)
            .expect_err("path traversal is not a backup id");
        assert_eq!(hostile.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(
            runtime.get_status(&cid("after3")).backup_count,
            count_before
        );
    }

    #[test]
    fn tc035_injected_migration_fails_for_real_and_never_touches_the_main_database() {
        let root = TempRoot::new("injection");
        let runtime = migrated(&root);
        let db_before = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        let version_before = db_before.schema_version().expect("version");
        let tables_before = db_before.table_names().expect("tables");

        let failure = runtime
            .migrate(&cid("inject"), "inject-key-1", "broken_initial")
            .expect_err("the injected migration must really fail");
        assert_eq!(failure.code, "DB_MIGRATION_FAILED");
        assert!(!failure.retryable);
        assert_eq!(failure.correlation_id, cid("inject"));

        // Main database is completely unchanged.
        assert_eq!(runtime.probe_state(), "READY");
        let db_after = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        assert_eq!(db_after.schema_version().expect("version"), version_before);
        assert_eq!(db_after.table_names().expect("tables"), tables_before);

        // The injection scratch database is a real SQLite file with zero tables
        // and a real unstartable marker carrying the stable code.
        let header = std::fs::read(&runtime.injection_db_path).expect("injection db");
        assert_eq!(&header[..16], b"SQLite format 3\0");
        let marker = DbRuntime::marker_for(&runtime.injection_db_path);
        let marker_text = std::fs::read_to_string(&marker).expect("unstartable marker");
        assert!(marker_text.contains("DB_MIGRATION_FAILED"));
        let injection = Db::open_for_restore(&DbConfig::new(runtime.injection_db_path.clone()))
            .expect("escape hatch for inspection");
        assert!(injection.table_names().expect("tables").is_empty());
        assert_eq!(injection.schema_version().expect("version"), None);
        assert!(injection.is_marked_unstartable());
        assert_eq!(runtime.probe_injection_state(), "UNSTARTABLE");

        let status = runtime.get_status(&cid("status"));
        assert_eq!(status.db_state, "READY");
        assert_eq!(status.injection.db_state, "UNSTARTABLE");
        assert_eq!(
            status.injection.last_error_code.as_deref(),
            Some("DB_MIGRATION_FAILED")
        );
        assert!(status.injection.unstartable);
        assert!(status.injection.unstartable_marker.is_some());
        assert!(!status.injection.target_database.ends_with("maestro.db"));
        assert_ne!(
            Path::new(&status.injection.target_database),
            runtime.db_path.as_path()
        );
    }

    #[test]
    fn tc035_failed_injection_replays_without_recreating_the_scratch_database() {
        let root = TempRoot::new("injection-replay");
        let runtime = migrated(&root);
        let first = runtime
            .migrate(&cid("inject-1"), "inject-key-2", "broken_initial")
            .expect_err("first injection fails");
        assert_eq!(first.code, "DB_MIGRATION_FAILED");
        let marker = DbRuntime::marker_for(&runtime.injection_db_path);
        let marker_before = std::fs::read(&marker).expect("marker");
        let db_bytes_before = std::fs::read(&runtime.injection_db_path).expect("db");

        let replay = runtime
            .migrate(&cid("inject-2"), "inject-key-2", "broken_initial")
            .expect_err("replay returns the recorded failure");
        assert_eq!(replay.code, "DB_MIGRATION_FAILED");
        assert_eq!(replay.correlation_id, cid("inject-2"));
        // A replay must not reset/recreate the scratch database.
        assert_eq!(std::fs::read(&marker).expect("marker"), marker_before);
        assert_eq!(
            std::fs::read(&runtime.injection_db_path).expect("db"),
            db_bytes_before
        );
    }

    #[test]
    fn tc035_restore_recovers_an_unstartable_database() {
        let root = TempRoot::new("restore-unstartable");
        let runtime = migrated(&root);
        let first = backup(&runtime, "backup-key-recovery");
        // Simulate the fail-closed marker a crashed/failed migration leaves.
        std::fs::write(
            DbRuntime::marker_for(&runtime.db_path),
            "code=DB_MIGRATION_FAILED\ndetail=test\n",
        )
        .expect("write marker");
        assert_eq!(runtime.probe_state(), "UNSTARTABLE");
        assert!(runtime.get_status(&cid("marked")).unstartable);

        let restored = runtime
            .restore(
                &cid("recover"),
                "recover-key",
                &first.backup_id,
                "1.8.0",
                true,
            )
            .expect("restore is the sanctioned recovery");
        assert_eq!(restored.state, "RESTORED");
        assert!(!DbRuntime::marker_for(&runtime.db_path).exists());
        assert_eq!(runtime.probe_state(), "READY");
    }

    // ------------------------------------------------------------------
    // TC-106 — idempotency
    // ------------------------------------------------------------------

    #[test]
    fn tc106_backup_replay_creates_no_second_snapshot() {
        let root = TempRoot::new("backup-idem");
        let runtime = migrated(&root);
        let first = backup(&runtime, "backup-key-idem");
        assert_eq!(runtime.get_status(&cid("s1")).backup_count, 1);

        let replay = runtime
            .backup(&cid("backup-replay"), "backup-key-idem")
            .expect("replay");
        assert_eq!(replay.state, "IDEMPOTENT_REPLAY");
        assert!(replay.replayed);
        assert_eq!(replay.backup_id, first.backup_id);
        assert_eq!(replay.snapshot_sha256, first.snapshot_sha256);
        assert_eq!(replay.correlation_id, cid("backup-replay"));
        assert_eq!(runtime.get_status(&cid("s2")).backup_count, 1);

        // A new key is a new operation and does produce a new snapshot.
        let second = backup(&runtime, "backup-key-2");
        assert_eq!(second.state, "BACKED_UP");
        assert_ne!(second.backup_id, first.backup_id);
        assert_eq!(runtime.get_status(&cid("s3")).backup_count, 2);
    }

    #[test]
    fn tc106_restore_replay_creates_no_third_snapshot() {
        let root = TempRoot::new("restore-idem");
        let runtime = migrated(&root);
        let first = backup(&runtime, "backup-key-r");
        let restored = runtime
            .restore(
                &cid("restore-1"),
                "restore-key-idem",
                &first.backup_id,
                "1.8.0",
                true,
            )
            .expect("restore");
        assert_eq!(runtime.get_status(&cid("s1")).backup_count, 2);

        let replay = runtime
            .restore(
                &cid("restore-2"),
                "restore-key-idem",
                &first.backup_id,
                "1.8.0",
                true,
            )
            .expect("replay");
        assert_eq!(replay.state, "IDEMPOTENT_REPLAY");
        assert!(replay.replayed);
        assert_eq!(replay.restored_backup_id, restored.restored_backup_id);
        assert_eq!(replay.pre_restore_backup_id, restored.pre_restore_backup_id);
        assert_eq!(replay.correlation_id, cid("restore-2"));
        // This is the scenario-03 invariant: a replay must not create a third
        // (second pre-restore) snapshot.
        assert_eq!(runtime.get_status(&cid("s2")).backup_count, 2);
    }

    #[test]
    fn tc043_same_key_with_a_different_body_is_a_conflict() {
        let root = TempRoot::new("conflict");
        let runtime = migrated(&root);
        let first = backup(&runtime, "backup-key-conflict");
        runtime
            .restore(
                &cid("restore-ok"),
                "conflict-key",
                &first.backup_id,
                "1.8.0",
                true,
            )
            .expect("first restore");

        let conflict = runtime
            .restore(
                &cid("restore-conflict"),
                "conflict-key",
                &first.backup_id,
                "1.3.0",
                true,
            )
            .expect_err("same key, different body must conflict");
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
        assert!(!conflict.retryable);
        assert_eq!(conflict.correlation_id, cid("restore-conflict"));
    }

    #[test]
    fn tc043_a_concurrent_mutation_reports_resource_busy() {
        let root = TempRoot::new("busy");
        let runtime = migrated(&root);
        // Hold the serialisation gate the way a long restore would.
        let _held = runtime.mutation_gate.lock().expect("gate");
        let busy = runtime
            .migrate(&cid("busy"), "busy-key", "none")
            .expect_err("a concurrent mutation must be rejected");
        assert_eq!(busy.code, "RESOURCE_BUSY");
        assert!(busy.retryable);
    }

    #[test]
    fn tc043_an_in_flight_processing_row_is_a_retryable_conflict() {
        let root = TempRoot::new("in-flight");
        let runtime = migrated(&root);
        let key = scoped_idempotency_key(
            "db.migrate",
            &target_scope_for_path(&runtime.db_path),
            "in-flight-key",
        );
        let hash = request_hash(serde_json::json!({ "failure_injection": "none" }));
        // Another process (or an earlier request) is still holding the key.
        // The row is written directly so the mutation gate is not involved: this
        // is exactly the "processing row younger than the TTL" branch.
        let db = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        begin_persistent(&db, &key, "db.migrate", &hash).expect("processing row");
        drop(db);

        let conflict = runtime
            .migrate(&cid("in-flight"), "in-flight-key", "none")
            .expect_err("an in-flight key must not run twice");
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
        assert!(conflict.retryable);
        assert_eq!(conflict.correlation_id, cid("in-flight"));
    }

    #[test]
    fn tc043_stale_processing_rows_become_retryable_after_startup_recovery() {
        let root = TempRoot::new("stale-processing");
        let runtime = migrated(&root);
        let key = scoped_idempotency_key(
            "db.migrate",
            &target_scope_for_path(&runtime.db_path),
            "stale-key",
        );
        let hash = request_hash(serde_json::json!({ "failure_injection": "none" }));
        let db = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        begin_persistent(&db, &key, "db.migrate", &hash).expect("processing row");
        // Age the row past the 10-minute TTL: a crashed process left it behind.
        let old = rfc3339_from_ms(now_ms().saturating_sub(IDEMPOTENCY_IN_PROGRESS_TTL_MS + 60_000));
        db.with(|connection| {
            connection
                .execute(
                    "UPDATE command_idempotency SET updated_at = ?1 WHERE idempotency_key = ?2",
                    [old.as_str(), key.as_str()],
                )
                .expect("age row");
            Ok(())
        })
        .expect("age row");
        assert!(read_idempotency_row(&db, &key)
            .expect("read row")
            .expect("row exists")
            .is_stale(now_ms()));
        drop(db);

        // Startup recovery turns it into `unknown`, which `decide` retries.
        runtime.recover_stale_processing();
        let db = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        assert_eq!(
            read_idempotency_row(&db, &key)
                .expect("read row")
                .expect("row exists")
                .state,
            "unknown"
        );
        drop(db);

        let retried = runtime
            .migrate(&cid("stale-retry"), "stale-key", "none")
            .expect("a recovered key may be retried");
        assert_eq!(retried.state, "NOOP");
        assert!(!retried.replayed);
    }

    // ------------------------------------------------------------------
    // TC-109 — state probes are real, never constants
    // ------------------------------------------------------------------

    #[test]
    fn tc109_db_state_probe_reflects_the_real_files() {
        let root = TempRoot::new("probe");
        let runtime = root.runtime();
        assert_eq!(runtime.probe_state(), "NOT_INITIALIZED");

        // A corrupt file is ERROR, not NOT_INITIALIZED and not NOT_CONFIGURED.
        std::fs::write(&runtime.db_path, b"this is not a sqlite database").expect("corrupt db");
        assert_eq!(runtime.probe_state(), "ERROR");
        let status = runtime.get_status(&cid("error"));
        assert_eq!(status.db_state, "ERROR");
        assert_eq!(status.schema_version, None);

        // A real migrated database is READY; adding the fail-closed marker makes
        // it UNSTARTABLE without changing the file.
        let root = TempRoot::new("probe-marked");
        let runtime = migrated(&root);
        assert_eq!(runtime.probe_state(), "READY");
        std::fs::write(
            DbRuntime::marker_for(&runtime.db_path),
            "code=DB_MIGRATION_FAILED\ndetail=test\n",
        )
        .expect("marker");
        assert_eq!(runtime.probe_state(), "UNSTARTABLE");
        assert_eq!(runtime.get_status(&cid("marked")).db_state, "UNSTARTABLE");
    }

    #[test]
    fn tc109_first_migration_session_only_failure_replays_from_the_session() {
        let root = TempRoot::new("session-replay");
        let runtime = root.runtime();
        // Before the first migration the persistent table cannot exist.
        assert_eq!(
            runtime.get_status(&cid("pre")).idempotency_scope,
            "session_only"
        );
        // The injected migration fails for real before any main database exists,
        // so both the `processing` and the `failed` rows are process-local.
        let first = runtime
            .migrate(&cid("session-first"), "session-key", "broken_initial")
            .expect_err("the injected migration must fail");
        assert_eq!(first.code, "DB_MIGRATION_FAILED");
        assert!(!runtime.db_path.exists(), "no main database was created");
        let marker = DbRuntime::marker_for(&runtime.injection_db_path);
        let marker_before = std::fs::read(&marker).expect("marker");
        let scratch_before = std::fs::read(&runtime.injection_db_path).expect("scratch db");

        // Same key + same body replays the recorded session failure: it must not
        // recreate the scratch database or touch the main database path.
        let replay = runtime
            .migrate(&cid("session-replay"), "session-key", "broken_initial")
            .expect_err("the recorded failure is replayed");
        assert_eq!(replay.code, "DB_MIGRATION_FAILED");
        assert_eq!(replay.correlation_id, cid("session-replay"));
        assert_eq!(std::fs::read(&marker).expect("marker"), marker_before);
        assert_eq!(
            std::fs::read(&runtime.injection_db_path).expect("scratch db"),
            scratch_before
        );
        assert!(!runtime.db_path.exists());
    }

    #[test]
    fn tc109_the_first_migration_key_replays_after_the_persistent_switch() {
        let root = TempRoot::new("first-key-replay");
        let runtime = root.runtime();
        let first = runtime
            .migrate(&cid("first"), "first-key", "none")
            .expect("first migrate");
        assert_eq!(first.state, "MIGRATED");
        // The successful first migrate persisted its own row, so replaying the
        // very first key is served by the persistent table.
        let replay = runtime
            .migrate(&cid("first-replay"), "first-key", "none")
            .expect("first key replay");
        assert_eq!(replay.state, "IDEMPOTENT_REPLAY");
        assert!(replay.replayed);
        // A replay returns the recorded payload verbatim (the first migrate
        // applied 4 migrations), with only state/replayed/correlation_id updated.
        assert_eq!(replay.applied_count, first.applied_count);
        assert_eq!(replay.correlation_id, cid("first-replay"));
        assert_eq!(
            runtime.get_status(&cid("post")).idempotency_scope,
            "persistent"
        );
    }

    #[test]
    fn tc043_restore_error_audit_line_carries_every_bound_field() {
        // The frozen WP-D format for `outcome=error` carries the same bindings as
        // the success line. Removing any field from the builder fails this test.
        let line = restore_error_audit_line(
            "cid-016-restore-audit-00000001",
            "backup-v1_4_0-1796753868594261900",
            "1.4.0",
            None,
            "DB_RESTORE_VERSION_MISMATCH",
        );
        for needle in [
            "command=db.restore",
            "outcome=error",
            "code=DB_RESTORE_VERSION_MISMATCH",
            "correlation_id=cid-016-restore-audit-00000001",
            "backup_id=backup-v1_4_0-1796753868594261900",
            "expected_version=1.4.0",
            "pre_restore_backup_id=-",
        ] {
            assert!(
                line.contains(needle),
                "audit line is missing {needle}: {line}"
            );
        }
        // Once 005 has made its safety snapshot, the error line carries its id.
        let with_pre = restore_error_audit_line(
            "cid-016-restore-audit-00000002",
            "backup-v1_4_0-1",
            "1.4.0",
            Some("backup-v1_4_0-2"),
            "DB_RESTORE_FAILED",
        );
        assert!(with_pre.contains("pre_restore_backup_id=backup-v1_4_0-2"));
        // Caller input cannot forge a second audit line.
        let hostile = restore_error_audit_line("cid", "b\ninjected", "1.4.0", None, "X");
        assert!(
            !hostile.contains('\n'),
            "control characters must be neutralised"
        );
        // The success line carries the same binding fields (and the schema).
        let ok = restore_ok_audit_line("cid", "b1", "1.4.0", "b2", "1.4.0");
        assert!(ok.contains("outcome=ok"));
        assert!(ok.contains("backup_id=b1 expected_version=1.4.0 pre_restore_backup_id=b2"));
        assert!(ok.contains("schema_version=1.4.0"));
    }

    #[test]
    fn tc043_a_failed_idempotency_write_uses_the_operation_correlation_id() {
        let root = TempRoot::new("write-cid");
        let runtime = migrated(&root);
        let db = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        // Make the persistent write fail: the table is the only thing missing.
        db.with(|connection| {
            connection
                .execute("DROP TABLE command_idempotency", [])
                .expect("drop idempotency table");
            Ok(())
        })
        .expect("drop");
        let error = runtime
            .write_idempotency(
                Some(&db),
                "k",
                "db.restore",
                "h",
                "{}",
                STATE_COMPLETED,
                "cid-016-write-failure-00000001",
            )
            .expect_err("a missing table makes the write fail");
        assert_eq!(
            error.correlation_id, "cid-016-write-failure-00000001",
            "the failure must carry the operation cid, not a hardcoded token"
        );
    }

    #[test]
    fn tc109_get_status_does_not_create_the_backup_directory() {
        let root = TempRoot::new("status-side-effect");
        let runtime = migrated(&root);
        // A real backup creates the directory; remove it and prove `getStatus`
        // does not recreate it (read-only means read-only).
        std::fs::remove_dir_all(&runtime.backup_dir).expect("remove backups dir");
        assert!(!runtime.backup_dir.exists());
        let status = runtime.get_status(&cid("status"));
        assert_eq!(status.backup_count, 0);
        assert!(
            !runtime.backup_dir.exists(),
            "db.getStatus must not create backups/ as a side effect"
        );
    }

    // ------------------------------------------------------------------
    // Contract conformance (the schema file is the authority)
    // ------------------------------------------------------------------

    #[test]
    fn tc109_result_json_conforms_to_the_contract_definitions() {
        let root = TempRoot::new("schema");
        let runtime = migrated(&root);
        let status = runtime.get_status(&cid("schema-status"));
        validate_definition(
            "DbGetStatusResult",
            &serde_json::to_value(&status).expect("json"),
        )
        .expect("DbGetStatusResult example");

        let migrated = runtime
            .migrate(&cid("schema-migrate"), "schema-migrate", "none")
            .expect("noop migrate");
        validate_definition(
            "DbMigrateResult",
            &serde_json::to_value(&migrated).expect("json"),
        )
        .expect("DbMigrateResult example");

        let backup = backup(&runtime, "schema-backup");
        validate_definition(
            "DbBackupResult",
            &serde_json::to_value(&backup).expect("json"),
        )
        .expect("DbBackupResult example");

        let restore = runtime
            .restore(
                &cid("schema-restore"),
                "schema-restore",
                &backup.backup_id,
                "1.8.0",
                true,
            )
            .expect("restore");
        validate_definition(
            "DbRestoreResult",
            &serde_json::to_value(&restore).expect("json"),
        )
        .expect("DbRestoreResult example");

        // Request examples, positive and negative.
        validate_definition("DbGetStatusRequest", &serde_json::json!({}))
            .expect("DbGetStatusRequest example");
        validate_definition(
            "DbMigrateRequest",
            &serde_json::json!({"idempotency_key": "k", "failure_injection": "none"}),
        )
        .expect("DbMigrateRequest example");
        validate_definition(
            "DbBackupRequest",
            &serde_json::json!({"idempotency_key": "k"}),
        )
        .expect("DbBackupRequest example");
        validate_definition(
            "DbRestoreRequest",
            &serde_json::json!({
                "idempotency_key": "k",
                "backup_id": "b1",
                "expected_version": "1.4.0",
                "confirm": true,
            }),
        )
        .expect("DbRestoreRequest example");
        assert!(
            validate_definition(
                "DbRestoreRequest",
                &serde_json::json!({
                    "idempotency_key": "k",
                    "backup_id": "b1",
                    "expected_version": "1.4.0",
                    "confirm": false,
                }),
            )
            .is_err(),
            "confirm: false must violate the const:true contract"
        );
        assert!(
            validate_definition(
                "DbMigrateRequest",
                &serde_json::json!({"idempotency_key": "k"}),
            )
            .is_err(),
            "failure_injection is required"
        );
    }

    // ------------------------------------------------------------------
    // Helpers
    // ------------------------------------------------------------------

    fn ledger_rows(runtime: &DbRuntime) -> i64 {
        let db = Db::open(&DbConfig::new(runtime.db_path.clone())).expect("open");
        db.with(|connection| {
            let count: i64 = connection
                .query_row(
                    "SELECT count(*) FROM schema_meta WHERE key LIKE 'migration.%.sha256'",
                    [],
                    |row| row.get(0),
                )
                .expect("count ledger");
            Ok(count)
        })
        .expect("ledger rows")
    }

    /// Minimal Draft 2020-12 evaluator for the keywords the DB defs use.
    fn validate_definition(name: &str, instance: &Value) -> Result<(), String> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/ipc.schema.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let schema: Value =
            serde_json::from_str(&text).map_err(|error| format!("invalid schema JSON: {error}"))?;
        let definition = schema
            .get("$defs")
            .and_then(|defs| defs.get(name))
            .ok_or_else(|| format!("$defs/{name} is missing"))?
            .clone();
        validate_value(instance, &definition, &schema)
    }

    fn validate_value(value: &Value, schema: &Value, root: &Value) -> Result<(), String> {
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            let name = reference
                .strip_prefix("#/$defs/")
                .ok_or_else(|| format!("unsupported $ref {reference}"))?;
            let target = root
                .get("$defs")
                .and_then(|defs| defs.get(name))
                .ok_or_else(|| format!("unresolved $ref {reference}"))?
                .clone();
            return validate_value(value, &target, root);
        }
        if let Some(expected) = schema.get("const") {
            if value != expected {
                return Err(format!("expected const {expected}, got {value}"));
            }
        }
        if let Some(allowed) = schema.get("enum").and_then(Value::as_array) {
            if !allowed.contains(value) {
                return Err(format!("{value} is not one of {allowed:?}"));
            }
        }
        if let Some(kind) = schema.get("type") {
            let accepted: Vec<&str> = match kind {
                Value::String(kind) => vec![kind.as_str()],
                Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            if !accepted.iter().any(|kind| type_matches(value, kind)) {
                return Err(format!("type mismatch: {value} is not any of {accepted:?}"));
            }
        }
        if let Some(minimum) = schema.get("minLength").and_then(Value::as_u64) {
            if let Some(text) = value.as_str() {
                if (text.chars().count() as u64) < minimum {
                    return Err(format!("{text:?} is shorter than {minimum}"));
                }
            }
        }
        if let Some(minimum) = schema.get("minimum").and_then(Value::as_i64) {
            match value.as_i64() {
                Some(number) if number >= minimum => {}
                _ => return Err(format!("{value} is below the minimum {minimum}")),
            }
        }
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            let object = value
                .as_object()
                .ok_or_else(|| format!("required applies to an object, got {value}"))?;
            for key in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(key) {
                    return Err(format!("missing required property {key}"));
                }
            }
        }
        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            let object = value
                .as_object()
                .ok_or_else(|| format!("properties applies to an object, got {value}"))?;
            for (key, property_schema) in properties {
                if let Some(field) = object.get(key) {
                    validate_value(field, property_schema, root)?;
                }
            }
            if schema.get("additionalProperties") == Some(&Value::Bool(false)) {
                for key in object.keys() {
                    if !properties.contains_key(key) {
                        return Err(format!("unexpected property {key}"));
                    }
                }
            }
        }
        if let Some(items) = schema.get("items") {
            if let Some(array) = value.as_array() {
                for item in array {
                    validate_value(item, items, root)?;
                }
            }
        }
        Ok(())
    }

    fn type_matches(value: &Value, kind: &str) -> bool {
        match kind {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            "number" => value.is_number(),
            "integer" => {
                value.as_i64().is_some()
                    || value.as_u64().is_some()
                    || value
                        .as_f64()
                        .map(|number| number.fract() == 0.0)
                        .unwrap_or(false)
            }
            "null" => value.is_null(),
            _ => false,
        }
    }
}
