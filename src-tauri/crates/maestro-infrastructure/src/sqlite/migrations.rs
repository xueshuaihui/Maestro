//! Migration loading, verification and application.
//!
//! ## Why the chain is version-gated and not "run everything in order"
//!
//! The published migrations are **not** a linear chain that can be replayed from
//! an empty database:
//!
//! - `0001_initial.sql` already *is* the V1.2.0 baseline; it writes
//!   `schema_version = 1.2.0`.
//! - `0002_v1_1_to_v1_2.sql` upgrades an **existing V1.1.0** database to 1.2.0.
//!   Running it on a fresh 1.2.0 database fails with `duplicate column name:
//!   work_item_revision_id`, because 0001 already created that column.
//! - `0003`, `0004`, `0005` and `0006` then upgrade 1.2.0 → 1.3.0 → 1.4.0 → 1.5.0 → 1.6.0.
//!
//! So the two real paths are:
//!
//! ```text
//! empty      --0001--> 1.2.0 --0003--> 1.3.0 --0004--> 1.4.0 --0005--> 1.5.0 --0006--> 1.6.0
//! V1.1.0 db             --0002--> 1.2.0 --0003--> 1.3.0 --0004--> 1.4.0 --0005--> 1.5.0 --0006--> 1.6.0
//! ```
//!
//! The authority for this is the repository's own migration tests
//! (`tests/test_migration_v1_1_to_v1_2.py` and friends), which each apply one
//! migration to the matching `tests/fixtures/schema_v1_*.sql` fixture. This module
//! encodes the same facts in [`PUBLISHED_MIGRATIONS`] and fails closed when a
//! migration file has no declaration there — adding `0005` without declaring which
//! version it upgrades from is a loud error, not a silent skip.
//!
//! ## Two shapes of migration
//!
//! `0001` has no transaction of its own; `0002`, `0003`, `0004`, `0005` and `0006` open
//! with `BEGIN IMMEDIATE;` and `COMMIT;`. Wrapping the second kind fails with
//! "cannot start a transaction within a transaction". The shape is detected from
//! the engine's own answer instead of grepping the SQL, because the files also
//! contain `CREATE TRIGGER ... BEGIN ... END;` bodies that a naive text search
//! would mistake for a transaction opener.
//!
//! ## What the manifest gate does not do
//!
//! [`crate::MigrationManifest`] validates names, ordering and non-empty checksums.
//! It never hashes a file. Comparing a recorded checksum with the bytes it claims
//! to describe is this module's job, and it is what turns an in-place edit of a
//! published migration into a hard error instead of a silently different history.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::backup::{now_iso8601, BackupRecord, BackupStore};
use super::connection::{has_table, set_foreign_keys_on, ForeignKeyViolation};
use super::{sha256_hex, Db, DbError, DbErrorCode};
use crate::{MigrationEntry, MigrationManifest};

/// `schema_meta` key prefix that records which migrations were applied.
const LEDGER_PREFIX: &str = "migration.";
const LEDGER_DIGEST_SUFFIX: &str = ".sha256";
const LEDGER_APPLIED_SUFFIX: &str = ".applied_at";
/// Auxiliary scripts that live next to the migrations but are not migrations.
const AUXILIARY_PREFIX: &str = "preflight";

/// The published migration chain: `(version, applies_from, target_version)`.
///
/// `applies_from = None` marks the bootstrap: it applies only to an empty
/// database. Every other entry applies only when the database sits at exactly the
/// version it upgrades from — a database at an unknown version is not guessed at,
/// it fails the post-check instead.
///
/// Keep this in step with `migrations/*.sql`. [`load_migrations`] rejects a file
/// that has no declaration here. The opposite direction — a declaration with no
/// file — is asserted for the shipped directory by
/// `loads_every_published_migration_in_order`, not by the loader: the loader is
/// also used against deliberately partial directories (tests, tooling), so
/// rejecting a subset would make it unusable for those callers.
pub const PUBLISHED_MIGRATIONS: &[(u32, Option<&str>, &str)] = &[
    // 0001_initial.sql — the V1.2.0 baseline, for a brand new database.
    (1, None, "1.2.0"),
    // 0002_v1_1_to_v1_2.sql — data upgrade for databases that are still on V1.1.
    (2, Some("1.1.0"), "1.2.0"),
    // 0003_v1_2_to_v1_3.sql — agent client discovery.
    (3, Some("1.2.0"), "1.3.0"),
    // 0004_v1_3_to_v1_4.sql — execution journal, artifact governance, knowledge.
    (4, Some("1.3.0"), "1.4.0"),
    // 0005_v1_4_to_v1_5.sql — built-in job role fields (prompt, execution_rules,
    // skill_catalog, builtin_key) on role_versions.
    (5, Some("1.4.0"), "1.5.0"),
    // 0006_v1_5_to_v1_6.sql — built-in workflow identity (builtin_key) and
    // deprecation metadata on workflow_versions.
    (6, Some("1.5.0"), "1.6.0"),
    // 0007_v1_6_to_v1_7.sql — V2.0 one-line launch execution plans and draft confidence.
    (7, Some("1.6.0"), "1.7.0"),
    // 0008_v1_7_to_v1_8.sql — V2.0 session / knowledge / node-fact schema backfill (0007 stays frozen).
    (8, Some("1.7.0"), "1.8.0"),
];

/// The version a database reaches after every applicable migration.
pub fn latest_published_version() -> &'static str {
    PUBLISHED_MIGRATIONS
        .last()
        .map(|(_, _, target)| *target)
        .unwrap_or("unknown")
}

/// One migration file, loaded, hashed and placed on the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationFile {
    pub version: u32,
    pub name: String,
    pub file_name: String,
    /// Lowercase hex SHA-256 of the file bytes.
    pub checksum: String,
    /// The version this migration upgrades from; `None` means "empty database".
    pub applies_from: Option<String>,
    /// The version the database reports after this migration.
    pub target_version: String,
    sql: String,
}

/// One migration that was applied in this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMigration {
    pub version: u32,
    pub name: String,
    pub checksum: String,
    /// `true` when the script carried its own `BEGIN`/`COMMIT`.
    pub self_transacting: bool,
    pub target_version: String,
}

/// One migration that this database does not need, and why.
///
/// Reported rather than hidden: "0002 was not applied" is the single most
/// surprising fact about this chain, so a caller can see it instead of inferring
/// it from a version number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaivedMigration {
    pub version: u32,
    pub file_name: String,
    pub reason: String,
}

/// What a call to [`MigrationRunner::migrate`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub applied: Vec<AppliedMigration>,
    pub waived: Vec<WaivedMigration>,
    pub schema_version: Option<String>,
    /// Snapshot taken before touching an existing database, if one was needed.
    pub pre_migration_backup: Option<BackupRecord>,
    /// Dangling references that already existed when this run started and were
    /// carried over unchanged. They are reported, not fixed, and they do not
    /// block the upgrade; only violations this run introduced do.
    pub tolerated_foreign_key_violations: Vec<ForeignKeyViolation>,
}

impl MigrationReport {
    /// Whether the database was left completely untouched.
    pub fn is_noop(&self) -> bool {
        self.applied.is_empty()
    }
}

/// Load every migration in `dir`, hash it, place it on the published chain and
/// validate the set.
///
/// Fails closed on anything unexpected: an unreadable directory, a `.sql` file
/// whose name is not `NNNN_name.sql`, a migration missing from
/// [`PUBLISHED_MIGRATIONS`], a duplicate version, a non-UTF-8 body. Silently
/// skipping a misnamed or undeclared migration would let a database be built from
/// an incomplete history while every check reported success.
pub fn load_migrations(dir: &Path) -> Result<Vec<MigrationFile>, DbError> {
    let read_dir = std::fs::read_dir(dir).map_err(|error| {
        DbError::new(
            DbErrorCode::ManifestInvalid,
            format!("cannot read migration directory {}: {error}", dir.display()),
        )
    })?;

    let mut candidates: Vec<String> = Vec::new();
    for entry in read_dir {
        let entry = entry.map_err(|error| {
            DbError::new(
                DbErrorCode::ManifestInvalid,
                format!("cannot read migration directory {}: {error}", dir.display()),
            )
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if !file_name.to_ascii_lowercase().ends_with(".sql") {
            continue;
        }
        if file_name.starts_with(AUXILIARY_PREFIX) {
            continue;
        }
        candidates.push(file_name);
    }
    if candidates.is_empty() {
        return Err(DbError::new(
            DbErrorCode::ManifestInvalid,
            format!("no migrations found in {}", dir.display()),
        ));
    }
    // Sorting first makes the manifest order deterministic; the gate below still
    // rejects duplicates, which sorting must not paper over.
    candidates.sort();

    let mut files = Vec::with_capacity(candidates.len());
    let mut gate_entries = Vec::with_capacity(candidates.len());
    for file_name in &candidates {
        let bytes = std::fs::read(dir.join(file_name)).map_err(|error| {
            DbError::new(
                DbErrorCode::ManifestInvalid,
                format!("cannot read migration {file_name}: {error}"),
            )
        })?;
        let digest = sha256_hex(&bytes);
        let entry =
            MigrationEntry::parse(file_name, format!("sha256:{digest}")).map_err(|error| {
                DbError::new(
                    DbErrorCode::ManifestInvalid,
                    format!("{file_name} is not a valid migration name: {error}"),
                )
            })?;
        let Some((_, applies_from, target_version)) = PUBLISHED_MIGRATIONS
            .iter()
            .find(|(version, _, _)| *version == entry.version)
        else {
            return Err(DbError::new(
                DbErrorCode::ManifestInvalid,
                format!(
                    "migration {file_name} (version {}) is not declared in PUBLISHED_MIGRATIONS; \
                     record which schema version it upgrades from before it can be applied",
                    entry.version
                ),
            ));
        };
        let sql = String::from_utf8(bytes).map_err(|error| {
            DbError::new(
                DbErrorCode::ManifestInvalid,
                format!("migration {file_name} is not UTF-8: {error}"),
            )
        })?;
        files.push(MigrationFile {
            version: entry.version,
            name: entry.name.clone(),
            file_name: file_name.clone(),
            checksum: digest,
            applies_from: applies_from.map(str::to_string),
            target_version: (*target_version).to_string(),
            sql,
        });
        gate_entries.push(entry);
    }

    MigrationManifest::build(gate_entries).map_err(|error| {
        DbError::new(
            DbErrorCode::ManifestInvalid,
            format!(
                "migration manifest in {} is invalid: {error}",
                dir.display()
            ),
        )
    })?;

    Ok(files)
}

/// Applied migrations, as recorded inside the database itself.
///
/// The ledger lives in `schema_meta` rather than in a table of its own: adding a
/// table would be a schema change, and a schema change would need its own
/// contracts update and decision level. `schema_meta` is a key/value table that
/// already exists in every version of the schema, so recording
/// `migration.<version>.sha256` there costs nothing and changes nothing.
fn read_ledger(connection: &Connection) -> Result<BTreeMap<u32, String>, DbError> {
    let mut ledger = BTreeMap::new();
    if !has_table(connection, "schema_meta")? {
        return Ok(ledger);
    }
    let mut statement = connection
        .prepare("SELECT key, value FROM schema_meta WHERE key LIKE ?1")
        .map_err(|error| {
            DbError::sqlite(DbErrorCode::MigrationFailed, "read migration ledger", error)
        })?;
    let mut rows = statement
        .query([format!("{LEDGER_PREFIX}%{LEDGER_DIGEST_SUFFIX}")])
        .map_err(|error| {
            DbError::sqlite(DbErrorCode::MigrationFailed, "read migration ledger", error)
        })?;
    while let Some(row) = rows.next().map_err(|error| {
        DbError::sqlite(DbErrorCode::MigrationFailed, "read migration ledger", error)
    })? {
        let key: String = row.get(0).map_err(|error| {
            DbError::sqlite(DbErrorCode::MigrationFailed, "read migration ledger", error)
        })?;
        let value: String = row.get(1).map_err(|error| {
            DbError::sqlite(DbErrorCode::MigrationFailed, "read migration ledger", error)
        })?;
        let version = key
            .strip_prefix(LEDGER_PREFIX)
            .and_then(|rest| rest.strip_suffix(LEDGER_DIGEST_SUFFIX))
            .and_then(|digits| digits.parse::<u32>().ok());
        if let Some(version) = version {
            ledger.insert(version, value);
        }
    }
    Ok(ledger)
}

fn record_migration(
    connection: &Connection,
    file: &MigrationFile,
    applied_at: &str,
) -> Result<(), DbError> {
    let version = format!("{:04}", file.version);
    for (key, value) in [
        (
            format!("{LEDGER_PREFIX}{version}{LEDGER_DIGEST_SUFFIX}"),
            file.checksum.clone(),
        ),
        (
            format!("{LEDGER_PREFIX}{version}{LEDGER_APPLIED_SUFFIX}"),
            applied_at.to_string(),
        ),
    ] {
        connection
            .execute(
                "INSERT OR REPLACE INTO schema_meta (key, value) VALUES (?1, ?2)",
                rusqlite::params![key, value],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "record migration", error)
            })?;
    }
    Ok(())
}

/// Applies pending migrations to one database.
pub struct MigrationRunner<'a> {
    db: &'a Db,
    migrations_dir: PathBuf,
    backups: Option<BackupStore>,
}

impl<'a> MigrationRunner<'a> {
    pub fn new(db: &'a Db, migrations_dir: impl Into<PathBuf>) -> Self {
        Self {
            db,
            migrations_dir: migrations_dir.into(),
            backups: None,
        }
    }

    /// Where pre-migration snapshots go.
    ///
    /// Optional only for fresh databases and for tests that assert the refusal
    /// path; upgrading a database that already holds tables without a snapshot is
    /// rejected, because `migrations/README.md` requires a backup before every
    /// upgrade and an unenforced requirement is a comment, not a control.
    pub fn with_backups(mut self, backups: BackupStore) -> Self {
        self.backups = Some(backups);
        self
    }

    /// Apply every migration this database actually needs.
    ///
    /// `expected_schema_version` is the version the caller believes this database
    /// should end up at (for TASK-I1.1-016 that is `contracts/schema.sql`). Pass
    /// `None` when the caller has nothing to compare against.
    pub fn migrate(
        &self,
        expected_schema_version: Option<&str>,
    ) -> Result<MigrationReport, DbError> {
        // Fail closed on a database a previous run refused to certify. Opening it
        // is already refused by `Db::open`, but a handle can become marked while
        // it is alive (a failed run), and a retry on that handle must not touch
        // the file. Recovery is explicit: a verified `BackupStore::restore` or
        // `Db::clear_unstartable` after an operator decision.
        if self.db.is_marked_unstartable() {
            return Err(DbError::new(
                DbErrorCode::Unstartable,
                format!(
                    "database {} is marked unstartable ({}); restore it from a verified \
                     snapshot with BackupStore::restore, or call Db::clear_unstartable \
                     after an explicit operator decision",
                    self.db.path().display(),
                    self.db.unstartable_marker().display()
                ),
            ));
        }

        let files = load_migrations(&self.migrations_dir)?;
        let ledger = self.db.with(read_ledger)?;

        // Even with nothing pending, a migration that changed on disk after being
        // applied is a hard error: the database was built from bytes that no
        // longer exist.
        for file in &files {
            if let Some(recorded) = ledger.get(&file.version) {
                if recorded != &file.checksum {
                    return Err(DbError::new(
                        DbErrorCode::ChecksumMismatch,
                        format!(
                            "migration {} was already applied with checksum {recorded} but the file now hashes to {}; published migrations must not be edited",
                            file.file_name, file.checksum
                        ),
                    ));
                }
            }
        }

        let current_version = self.db.schema_version()?;
        let fresh_database = !self.db.has_user_tables()?;
        let (pending, waived) = plan(&files, &ledger, current_version.as_deref(), fresh_database);

        if pending.is_empty() {
            let schema_version = self.db.schema_version()?;
            self.check_expected_version(schema_version.as_deref(), expected_schema_version)?;
            // Nothing is pending, so every migration must be accounted for: either
            // recorded, or explicitly waived for this database.
            for file in &files {
                let recorded = ledger.contains_key(&file.version);
                let waived_here = waived.iter().any(|skipped| skipped.version == file.version);
                if !recorded && !waived_here {
                    return Err(DbError::new(
                        DbErrorCode::PostCheckFailed,
                        format!(
                            "migration {} is neither applied nor waived, but nothing is pending; \
                             the database is at version {:?} which no migration upgrades from",
                            file.file_name, schema_version
                        ),
                    ));
                }
            }
            return Ok(MigrationReport {
                applied: Vec::new(),
                waived,
                schema_version,
                pre_migration_backup: None,
                tolerated_foreign_key_violations: Vec::new(),
            });
        }

        // Snapshot before touching anything that already holds data.
        let pre_migration_backup = if fresh_database {
            None
        } else {
            match &self.backups {
                Some(store) => Some(store.create(self.db)?),
                None => {
                    return Err(DbError::new(
                        DbErrorCode::BackupFailed,
                        "refusing to migrate a non-empty database without a backup store: \
                         migrations/README.md requires a snapshot before every upgrade",
                    ))
                }
            }
        };

        // Baseline before the first migration touches the data, read through the
        // same connection and the same PRAGMA the post-check will use, so the two
        // sets are directly comparable.
        let fk_baseline = self.db.foreign_key_violation_detail()?;

        let result = self.apply_pending(&files, &pending, expected_schema_version, &fk_baseline);
        match result {
            Ok((applied, tolerated)) => {
                let schema_version = self.db.schema_version()?;
                self.db.clear_unstartable()?;
                Ok(MigrationReport {
                    applied,
                    waived,
                    schema_version,
                    pre_migration_backup,
                    tolerated_foreign_key_violations: tolerated,
                })
            }
            Err(error) => {
                // Fail closed: mark the file unusable, then try to put the
                // previous state back. The recovery outcome is appended to the
                // error because a caller that only sees the original failure
                // would not know whether the database is safe to reopen.
                let marker = self.db.mark_unstartable(error.code(), error.message());
                let recovery = self.recover(pre_migration_backup.as_ref());
                Err(DbError::new(
                    error.code(),
                    format!(
                        "{}; recovery: {}; marker: {}",
                        error.message(),
                        recovery,
                        if marker.is_ok() { "written" } else { "FAILED" }
                    ),
                ))
            }
        }
    }

    fn apply_pending(
        &self,
        files: &[MigrationFile],
        pending: &[&MigrationFile],
        expected_schema_version: Option<&str>,
        fk_baseline: &[ForeignKeyViolation],
    ) -> Result<(Vec<AppliedMigration>, Vec<ForeignKeyViolation>), DbError> {
        // The approved execution plan requires foreign key enforcement to be OFF
        // for the whole migration period: `0002` rebuilds tables (drop + recreate)
        // and a rebuild is exactly where enforcement aborts half-way. The PRAGMA
        // is set here, in autocommit, because `PRAGMA foreign_keys` is silently a
        // no-op inside a transaction.
        self.db.set_foreign_keys(false)?;

        let mut applied = Vec::with_capacity(pending.len());
        for file in pending {
            let self_transacting = self.apply_one(file)?;
            let applied_at = now_iso8601();
            self.db
                .with(|connection| record_migration(connection, file, &applied_at))?;
            applied.push(AppliedMigration {
                version: file.version,
                name: file.name.clone(),
                checksum: file.checksum.clone(),
                self_transacting,
                target_version: file.target_version.clone(),
            });
        }

        // Plan order: the consistency check runs while enforcement is still OFF
        // (it inspects the data regardless of the setting), and only after it is
        // clean is `foreign_keys` restored to ON.
        let tolerated = self.post_check(files, expected_schema_version, fk_baseline)?;
        set_foreign_keys_on_handle(self.db)?;
        Ok((applied, tolerated))
    }

    /// Apply one migration, returning whether it carried its own transaction.
    fn apply_one(&self, file: &MigrationFile) -> Result<bool, DbError> {
        // The runner, not the migration body, owns foreign key enforcement (see
        // `apply_pending`). Published scripts open with `PRAGMA foreign_keys = ON`,
        // which would silently undo the approved OFF state for the duration of
        // their transaction, so those statements are suppressed before execution.
        // It is a control the data being processed cannot override; the file's
        // checksum still covers the original bytes.
        let sql = without_foreign_key_pragmas(&file.sql);
        let wrapped = self.db.with_mut(|connection| {
            let transaction = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "begin migration", error)
            })?;
            match transaction.execute_batch(&sql) {
                Ok(()) => {
                    transaction.commit().map_err(|error| {
                        DbError::sqlite(DbErrorCode::MigrationFailed, "commit migration", error)
                    })?;
                    Ok(Some(()))
                }
                Err(error) => {
                    // Undo whatever the wrapper already executed, then decide.
                    if is_self_transaction_error(&error.to_string()) {
                        transaction.rollback().map_err(|rollback| {
                            DbError::sqlite(
                                DbErrorCode::MigrationFailed,
                                "rollback after nested transaction",
                                rollback,
                            )
                        })?;
                        Ok(None)
                    } else {
                        let failure = DbError::sqlite(
                            DbErrorCode::MigrationFailed,
                            &format!("apply migration {}", file.file_name),
                            error,
                        );
                        // A rollback that itself fails can leave an open
                        // transaction behind; it must not disappear from the
                        // returned error (the module doc promises no swallowed
                        // rusqlite error).
                        match transaction.rollback() {
                            Ok(()) => Err(failure),
                            Err(rollback) => Err(DbError::new(
                                failure.code(),
                                format!("{}; rollback also failed: {rollback}", failure.message()),
                            )),
                        }
                    }
                }
            }
        })?;

        if wrapped.is_some() {
            return Ok(false);
        }

        // The script manages its own BEGIN/COMMIT, so it runs unwrapped. If it
        // failed part-way it may have left its transaction open; close it here so
        // the handle is not handed back in an unrecoverable state.
        let executed = self.db.with(|connection| {
            connection.execute_batch(&sql).map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::MigrationFailed,
                    &format!("apply migration {}", file.file_name),
                    error,
                )
            })
        });
        if let Err(error) = executed {
            let rolled_back = self.db.with(|connection| {
                if connection.is_autocommit() {
                    return Ok(());
                }
                connection.execute_batch("ROLLBACK").map_err(|rollback| {
                    DbError::sqlite(
                        DbErrorCode::MigrationFailed,
                        "rollback after failed self-transacting migration",
                        rollback,
                    )
                })
            });
            return Err(match rolled_back {
                Ok(()) => error,
                Err(rollback) => DbError::new(
                    error.code(),
                    format!(
                        "{}; rollback also failed: {}",
                        error.message(),
                        rollback.message()
                    ),
                ),
            });
        }
        Ok(true)
    }

    fn post_check(
        &self,
        files: &[MigrationFile],
        expected_schema_version: Option<&str>,
        fk_baseline: &[ForeignKeyViolation],
    ) -> Result<Vec<ForeignKeyViolation>, DbError> {
        // Encodes the plan's order as an invariant instead of trusting the call
        // site: the consistency check must be the first thing that runs with the
        // migrated data, before enforcement is switched back on.
        let foreign_keys: i64 = self.db.with(|connection| {
            connection
                .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "read foreign_keys", error)
                })
        })?;
        if foreign_keys != 0 {
            return Err(DbError::new(
                DbErrorCode::PostCheckFailed,
                "foreign_keys was restored before the post-commit foreign_key_check; \
                 the plan requires the check while enforcement is still off",
            ));
        }

        // Compare against the pre-migration baseline. A dangling reference that
        // was already there is this database's history (a hand-inserted fixture,
        // an import), not damage done by this run; treating it as fatal freezes
        // that database out of every future upgrade, which is exactly what
        // happened to a real install on 2026-12-23 (`cli_installations` pointing
        // at a `cli_scan_runs` row that never existed). New violations still fail
        // closed, and tolerated ones are reported instead of hidden.
        let violations = self.db.foreign_key_violation_detail()?;
        let new_violations = introduced_violations(&violations, fk_baseline);
        if !new_violations.is_empty() {
            let shown = new_violations
                .iter()
                .take(5)
                .map(ForeignKeyViolation::describe)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(DbError::new(
                DbErrorCode::PostCheckFailed,
                format!(
                    "PRAGMA foreign_key_check reported {} violation(s), {} of them new since the pre-migration baseline ({} pre-existing tolerated): {}",
                    violations.len(),
                    new_violations.len(),
                    fk_baseline.len(),
                    shown
                ),
            ));
        }

        let schema_version = self.db.schema_version()?;
        self.check_expected_version(schema_version.as_deref(), expected_schema_version)?;

        // Every migration that claims to be part of the achieved state must be in
        // the ledger with the checksum of the bytes that produced it.
        let ledger = self.db.with(read_ledger)?;
        for file in files {
            let Some(recorded) = ledger.get(&file.version) else {
                // Never applied to this database: waived, or not needed here.
                continue;
            };
            if recorded != &file.checksum {
                return Err(DbError::new(
                    DbErrorCode::PostCheckFailed,
                    format!(
                        "migration {} is recorded with checksum {recorded}, file hashes to {}",
                        file.file_name, file.checksum
                    ),
                ));
            }
        }
        Ok(violations)
    }

    fn check_expected_version(
        &self,
        observed: Option<&str>,
        expected: Option<&str>,
    ) -> Result<(), DbError> {
        if let Some(expected) = expected {
            if observed != Some(expected) {
                return Err(DbError::new(
                    DbErrorCode::PostCheckFailed,
                    format!("schema version is {observed:?}, expected {expected}"),
                ));
            }
        }
        Ok(())
    }

    /// Put the database back after a failed migration.
    fn recover(&self, pre_migration_backup: Option<&BackupRecord>) -> String {
        match pre_migration_backup {
            None => {
                // Nothing was snapshotted because nothing existed yet. The file
                // cannot be deleted while this handle owns the open connection on
                // Windows, so the same observable state is reached through the
                // connection: every user object is dropped, leaving an empty
                // database with no schema version — the pre-migration invariant.
                match self.db.reset_to_empty() {
                    Ok(()) => format!(
                        "fresh database restored to its empty pre-migration state at {} \
                         (no user tables, no schema version); the unstartable marker is kept \
                         until an operator restores a snapshot or calls Db::clear_unstartable",
                        self.db.path().display()
                    ),
                    Err(error) => format!(
                        "could not restore the fresh database to its empty pre-migration \
                         state: {error}"
                    ),
                }
            }
            Some(record) => {
                let outcome = self.backups.as_ref().map(|store| {
                    store.restore(
                        self.db,
                        &record.id,
                        record.metadata.schema_version.as_deref(),
                    )
                });
                match outcome {
                    Some(Ok(_)) => match self.db.clear_unstartable() {
                        Ok(()) => format!("restored snapshot {} and cleared the marker", record.id),
                        Err(error) => format!(
                            "restored snapshot {} but could not clear the marker: {error}",
                            record.id
                        ),
                    },
                    Some(Err(error)) => {
                        format!("restore of snapshot {} FAILED: {error}", record.id)
                    }
                    None => "no backup store configured, cannot restore".to_string(),
                }
            }
        }
    }
}

/// Violations present after the migration that the baseline did not already have.
///
/// Two passes, because `rowid` is reliable for naming a row but not for matching
/// one across a rebuild:
///
/// 1. Exact match on the whole tuple. For a table that no migration rebuilt this
///    pins the new violation to the actual row, which is what an operator needs
///    to fix it.
/// 2. Count by identity `(table, parent, fkid)` for what is left. `0002` rebuilds
///    tables (drop + recreate), so a pre-existing violation comes back with a
///    different `rowid`; without this pass every upgrade of a V1.1 database would
///    report its own history as new. Counts, not sets, so a migration that adds a
///    second row dangling into the same missing parent still fails.
fn introduced_violations(
    after: &[ForeignKeyViolation],
    baseline: &[ForeignKeyViolation],
) -> Vec<ForeignKeyViolation> {
    let mut unmatched: Vec<&ForeignKeyViolation> = baseline.iter().collect();
    let mut candidates: Vec<&ForeignKeyViolation> = Vec::new();
    for violation in after {
        match unmatched.iter().position(|old| *old == violation) {
            Some(index) => {
                unmatched.remove(index);
            }
            None => candidates.push(violation),
        }
    }

    let mut budget: BTreeMap<(String, String, i64), usize> = BTreeMap::new();
    for violation in unmatched {
        *budget.entry(violation.identity()).or_insert(0) += 1;
    }
    let mut introduced = Vec::new();
    for violation in candidates {
        match budget.get_mut(&violation.identity()) {
            Some(remaining) if *remaining > 0 => *remaining -= 1,
            _ => introduced.push(violation.clone()),
        }
    }
    introduced
}

/// Remove `PRAGMA foreign_keys = ...` statements from a migration body.
///
/// The migration runner owns foreign key enforcement for the migration period
/// (the approved plan requires `foreign_keys = OFF` until the post-commit
/// `PRAGMA foreign_key_check` has passed). Published scripts open with
/// `PRAGMA foreign_keys = ON`, and SQLite applies that before their own
/// `BEGIN`, so leaving it in place would let a migration body override the
/// control. Removing it here keeps the ordering guarantee without editing a
/// published migration file, whose bytes the checksum ledger still covers.
///
/// Only whole-line statements are removed, which is how every published
/// migration writes it; anything else is left untouched so an unusual statement
/// fails loudly instead of being silently altered.
fn without_foreign_key_pragmas(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len());
    for line in sql.split_inclusive('\n') {
        let normalized = line.trim_start().to_ascii_lowercase();
        let suppress = normalized
            .strip_prefix("pragma")
            .is_some_and(|rest| rest.trim_start().starts_with("foreign_keys"));
        if suppress {
            out.push_str(
                "-- [migration runner] PRAGMA foreign_keys statement suppressed: \
                 the runner owns this control\n",
            );
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Decide which migrations apply to this database, and why the rest do not.
fn plan<'f>(
    files: &'f [MigrationFile],
    ledger: &BTreeMap<u32, String>,
    current_version: Option<&str>,
    fresh_database: bool,
) -> (Vec<&'f MigrationFile>, Vec<WaivedMigration>) {
    let mut pending = Vec::new();
    let mut waived = Vec::new();
    // Tracks the version the database would report after each step, so a chain of
    // several pending migrations gates correctly against a version that only
    // exists once their predecessors have run.
    let mut projected = current_version.map(str::to_string);

    for file in files {
        if ledger.contains_key(&file.version) {
            waived.push(WaivedMigration {
                version: file.version,
                file_name: file.file_name.clone(),
                reason: "already applied and recorded".to_string(),
            });
            continue;
        }
        let applies = match &file.applies_from {
            None => fresh_database,
            Some(from) => projected.as_deref() == Some(from.as_str()),
        };
        if applies {
            projected = Some(file.target_version.clone());
            pending.push(file);
        } else {
            let reason = match &file.applies_from {
                None => "bootstrap migration applies only to an empty database".to_string(),
                Some(from) => format!(
                    "upgrades from {from} but the database is at {}",
                    projected.as_deref().unwrap_or("no schema version")
                ),
            };
            waived.push(WaivedMigration {
                version: file.version,
                file_name: file.file_name.clone(),
                reason,
            });
        }
    }
    (pending, waived)
}

fn set_foreign_keys_on_handle(db: &Db) -> Result<(), DbError> {
    db.with(|connection| set_foreign_keys_on(connection, true))
}

/// Whether SQLite refused to open a transaction because one is already open.
fn is_self_transaction_error(message: &str) -> bool {
    message.contains("cannot start a transaction within a transaction")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sqlite::test_support::TempDir;
    use crate::sqlite::DbConfig;

    /// The repository's real migration directory.
    fn repo_migrations() -> PathBuf {
        // CARGO_MANIFEST_DIR is src-tauri/crates/maestro-infrastructure, so the
        // repository root is three levels up.
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("migrations")
    }

    fn repo_file(relative: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join(relative);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    }

    /// The repository's schema fixtures, one per historical version.
    fn fixture_sql(name: &str) -> String {
        repo_file(&format!("tests/fixtures/{name}"))
    }

    /// Sorted names of the schema objects of one kind.
    fn object_names(db: &Db, object_type: &str) -> Vec<String> {
        db.with(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT name FROM sqlite_master \
                     WHERE type = ?1 AND name NOT LIKE 'sqlite_%' ORDER BY name",
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "list schema objects", error)
                })?;
            let rows = statement
                .query_map([object_type], |row| row.get::<_, String>(0))
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "list schema objects", error)
                })?;
            let mut names = Vec::new();
            for row in rows {
                names.push(row.map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "list schema objects", error)
                })?);
            }
            Ok(names)
        })
        .expect("list schema objects")
    }

    fn fixture(dir: &Path) -> (Db, BackupStore) {
        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("db");
        let store = BackupStore::new(dir.join("backups")).expect("store");
        (db, store)
    }

    fn runner<'a>(db: &'a Db, store: &BackupStore) -> MigrationRunner<'a> {
        MigrationRunner::new(db, repo_migrations()).with_backups(store.clone())
    }

    fn applied_versions(report: &MigrationReport) -> Vec<u32> {
        report
            .applied
            .iter()
            .map(|applied| applied.version)
            .collect()
    }

    fn waived_versions(report: &MigrationReport) -> Vec<u32> {
        report.waived.iter().map(|waived| waived.version).collect()
    }

    #[test]
    fn loads_every_published_migration_in_order() {
        let files = load_migrations(&repo_migrations()).expect("load");
        let versions: Vec<u32> = files.iter().map(|file| file.version).collect();
        assert_eq!(versions, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        // preflight_v1_2.sql sits next to the migrations and is not one.
        assert!(files
            .iter()
            .all(|file| !file.file_name.starts_with("preflight")));
        assert!(files.iter().all(|file| file.checksum.len() == 64));
        assert_eq!(latest_published_version(), "1.8.0");
        // The declaration table must not drift from the directory. (Checked here
        // rather than in load_migrations: a partial directory is legitimate for
        // tooling and tests, but the shipped set must match exactly.)
        let declared: Vec<u32> = PUBLISHED_MIGRATIONS
            .iter()
            .map(|(version, _, _)| *version)
            .collect();
        assert_eq!(declared, versions);
    }

    #[test]
    fn a_renamed_migration_is_rejected_rather_than_skipped() {
        let dir = TempDir::new();
        std::fs::write(dir.path().join("oops_backup.sql"), "-- not a migration").expect("write");
        let err = load_migrations(dir.path()).expect_err("must fail closed");
        assert_eq!(err.code(), DbErrorCode::ManifestInvalid);
    }

    #[test]
    fn an_undeclared_migration_is_rejected_rather_than_guessed() {
        let dir = TempDir::new();
        std::fs::write(dir.path().join("0001_initial.sql"), "-- whatever").expect("write");
        std::fs::write(dir.path().join("0009_next.sql"), "-- not declared").expect("write");
        let err = load_migrations(dir.path()).expect_err("must fail closed");
        assert_eq!(err.code(), DbErrorCode::ManifestInvalid);
        assert!(err
            .message()
            .contains("not declared in PUBLISHED_MIGRATIONS"));
    }

    #[test]
    fn a_fresh_database_skips_the_v1_1_data_upgrade() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let report = runner(&db, &store)
            .migrate(Some("1.8.0"))
            .expect("migrate fresh database");

        assert_eq!(
            applied_versions(&report),
            vec![1, 3, 4, 5, 6, 7, 8],
            "0002 upgrades V1.1 databases; 0001 already produced its result"
        );
        assert_eq!(waived_versions(&report), vec![2]);
        assert!(report.waived[0].reason.contains("upgrades from 1.1.0"));

        assert_eq!(report.schema_version.as_deref(), Some("1.8.0"));
        assert!(report.pre_migration_backup.is_none());

        // 0001 is wrapped by the runner; 0003/0004/0005 carry their own
        // BEGIN/COMMIT.
        let shapes: Vec<(u32, bool)> = report
            .applied
            .iter()
            .map(|applied| (applied.version, applied.self_transacting))
            .collect();
        assert_eq!(
            shapes,
            vec![
                (1, false),
                (3, true),
                (4, true),
                (5, true),
                (6, true),
                (7, true),
                (8, true)
            ]
        );

        assert_eq!(
            db.schema_version().expect("version").as_deref(),
            Some("1.8.0")
        );
        assert_eq!(db.foreign_key_violations().expect("fk"), 0);
        // Enforcement is restored only after the post-commit check passed.
        let foreign_keys: i64 = db
            .with(|connection| {
                connection
                    .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                    .map_err(|error| DbError::sqlite(DbErrorCode::PostCheckFailed, "pragma", error))
            })
            .expect("pragma");
        assert_eq!(foreign_keys, 1, "foreign_keys must be ON after migrate");
        // docs/09 records the inventory: 48 tables at V1.2.0, 49 at V1.3.0 and 59
        // at V1.4.0. 0005 (V1.5.0) only adds columns to role_versions, so the
        // table count stays 59. A drift here means the chain and the document disagree.
        assert_eq!(db.table_names().expect("tables").len(), 62);
        assert!(!db.is_marked_unstartable());
    }

    #[test]
    fn the_migrated_schema_matches_the_contract_snapshot() {
        // docs/09: "正确性验证方式是从空库执行迁移，与加载 snapshot 后比较表/索引/触发器结构".
        // This is that comparison: the migrated database and the snapshot must agree
        // on the object sets, not merely on a version string.
        let dir = TempDir::new();
        let (migrated, store) = fixture(dir.path());
        runner(&migrated, &store)
            .migrate(Some("1.8.0"))
            .expect("migrate fresh database");

        let snapshot =
            Db::open(&DbConfig::new(dir.path().join("snapshot.db"))).expect("snapshot db");
        let contract = repo_file("contracts/schema.sql");
        snapshot
            .with(|connection| {
                connection.execute_batch(&contract).map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::PostCheckFailed,
                        "load contract snapshot",
                        error,
                    )
                })
            })
            .expect("load contract snapshot");

        for object_type in ["table", "index", "trigger", "view"] {
            let from_migrations = object_names(&migrated, object_type);
            let from_snapshot = object_names(&snapshot, object_type);
            assert_eq!(
                from_migrations, from_snapshot,
                "{object_type} sets differ between the migration chain and contracts/schema.sql"
            );
        }
        assert_eq!(
            snapshot.schema_version().expect("version").as_deref(),
            migrated.schema_version().expect("version").as_deref()
        );
    }

    #[test]
    fn a_v1_1_database_runs_the_data_upgrade_and_skips_the_bootstrap() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let fixture = fixture_sql("schema_v1_1.sql");
        db.with(|connection| {
            connection.execute_batch(&fixture).map_err(|error| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "load v1.1 fixture", error)
            })
        })
        .expect("load fixture");
        assert_eq!(
            db.schema_version().expect("version").as_deref(),
            Some("1.1.0")
        );

        let report = runner(&db, &store)
            .migrate(Some("1.8.0"))
            .expect("upgrade a V1.1 database");

        assert_eq!(
            applied_versions(&report),
            vec![2, 3, 4, 5, 6, 7, 8],
            "a V1.1 database needs the data upgrade, not a second bootstrap"
        );
        assert_eq!(waived_versions(&report), vec![1]);
        assert_eq!(report.schema_version.as_deref(), Some("1.8.0"));
        // It already held data, so it must have been snapshotted first.
        let snapshot = report
            .pre_migration_backup
            .expect("snapshot before upgrade");
        assert_eq!(snapshot.metadata.schema_version.as_deref(), Some("1.1.0"));
        assert_eq!(db.foreign_key_violations().expect("fk"), 0);
    }

    #[test]
    fn a_second_run_reruns_nothing() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let first = runner(&db, &store).migrate(Some("1.8.0")).expect("first");
        assert_eq!(first.applied.len(), 7);

        let second = runner(&db, &store).migrate(Some("1.8.0")).expect("second");
        assert!(second.is_noop(), "nothing must be re-applied");
        assert!(
            second.pre_migration_backup.is_none(),
            "no-op must not snapshot"
        );
        // After the first run, 0002 stays waived and the rest are recorded, so
        // nothing is left unaccounted for.
        assert_eq!(waived_versions(&second), vec![1, 2, 3, 4, 5, 6, 7, 8]);
        for entry in &second.waived {
            let reason = if entry.version == 2 {
                // 0002 was never applied to this database and still is not.
                "upgrades from 1.1.0"
            } else {
                "already applied"
            };
            assert!(
                entry.reason.contains(reason),
                "version {}: unexpected reason {:?}",
                entry.version,
                entry.reason
            );
        }
    }

    #[test]
    fn a_wrong_expected_version_fails_the_post_check() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let err = runner(&db, &store)
            .migrate(Some("1.9.9"))
            .expect_err("must reject");
        assert_eq!(err.code(), DbErrorCode::PostCheckFailed);
        assert!(err.message().contains("1.9.9"));
        assert!(db.is_marked_unstartable());
        // The same observable invariant as the injected-failure test: the
        // rejected run leaves the pre-migration (empty) database, not a 1.5.0
        // schema the caller was told was not accepted.
        assert_eq!(db.schema_version().expect("version"), None);
        assert!(db.table_names().expect("tables").is_empty());
    }

    #[test]
    fn an_unknown_schema_version_is_not_guessed_at() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch(
                    "CREATE TABLE schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                     INSERT INTO schema_meta(key, value) VALUES ('schema_version', '0.9.0');",
                )
                .map_err(|error| DbError::sqlite(DbErrorCode::MigrationFailed, "seed", error))?;
            Ok(())
        })
        .expect("seed");

        let err = runner(&db, &store)
            .migrate(Some("1.8.0"))
            .expect_err("must not guess");
        assert_eq!(err.code(), DbErrorCode::PostCheckFailed);
    }

    #[test]
    fn editing_an_applied_migration_is_rejected() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let migrations = dir.path().join("migrations");
        let bootstrap =
            "CREATE TABLE IF NOT EXISTS schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\
             INSERT OR REPLACE INTO schema_meta(key, value) VALUES ('schema_version', '1.2.0');\
             CREATE TABLE alpha (id INTEGER PRIMARY KEY);"
                .to_string();
        std::fs::create_dir_all(&migrations).expect("dir");
        std::fs::write(migrations.join("0001_initial.sql"), &bootstrap).expect("write");
        MigrationRunner::new(&db, migrations.clone())
            .with_backups(store.clone())
            .migrate(Some("1.2.0"))
            .expect("first apply");

        // Same version, different bytes: the database was built from a history
        // that no longer exists.
        std::fs::write(
            migrations.join("0001_initial.sql"),
            bootstrap.replace("alpha (id INTEGER", "alpha (id INTEGER, extra TEXT"),
        )
        .expect("tamper");

        let err = MigrationRunner::new(&db, migrations)
            .with_backups(store.clone())
            .migrate(Some("1.2.0"))
            .expect_err("must reject");
        assert_eq!(err.code(), DbErrorCode::ChecksumMismatch);
        assert!(err.message().contains("must not be edited"));
    }

    #[test]
    fn a_failing_migration_leaves_the_fresh_database_empty_and_unstartable() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let migrations = dir.path().join("migrations");
        std::fs::create_dir_all(&migrations).expect("dir");
        std::fs::write(
            migrations.join("0001_initial.sql"),
            "CREATE TABLE IF NOT EXISTS schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\
             INSERT OR REPLACE INTO schema_meta(key, value) VALUES ('schema_version', '1.2.0');",
        )
        .expect("write 0001");
        // 0003 upgrades from 1.2.0, which is exactly where 0001 leaves us, so this
        // one really does run — and then fails.
        std::fs::write(
            migrations.join("0003_v1_2_to_v1_3.sql"),
            "CREATE TABLE broken (id INTEGER PRIMARY KEY;\n",
        )
        .expect("write 0003");

        let err = MigrationRunner::new(&db, migrations)
            .with_backups(store.clone())
            .migrate(Some("1.3.0"))
            .expect_err("syntax error must fail");
        assert_eq!(err.code(), DbErrorCode::MigrationFailed);
        // The recovery outcome has to be machine-checkable: the old assertion
        // only looked for the "recovery:" prefix, which is emitted even when
        // recovery failed, so it could not tell success from failure.
        assert!(
            err.message().contains("empty pre-migration state"),
            "the fresh database must be restored to its pre-migration state, got: {}",
            err.message()
        );

        // The frozen output contract: schema version and table set are the
        // pre-migration ones (an empty database), not a half-applied schema.
        assert_eq!(db.schema_version().expect("version"), None);
        assert!(db.table_names().expect("tables").is_empty());
        assert!(!db.has_user_tables().expect("tables"));

        // ... and the file is explicitly marked unstartable.
        assert!(db.is_marked_unstartable());
        let marker = std::fs::read_to_string(db.unstartable_marker()).expect("marker");
        assert!(marker.contains("DB_MIGRATION_FAILED"));

        // A subsequent start must be refused, and the documented escape hatch
        // must be able to clear the marker so nobody is permanently wedged.
        let config = DbConfig::new(db.path());
        let refusal = Db::open(&config).expect_err("marked database must not start");
        assert_eq!(refusal.code(), DbErrorCode::Unstartable);
        let reopened = Db::open_for_restore(&config).expect("escape hatch");
        reopened.clear_unstartable().expect("clear");
        let clean = Db::open(&config).expect("a cleared database opens normally");
        assert_eq!(clean.schema_version().expect("version"), None);
        assert!(clean.table_names().expect("tables").is_empty());
    }

    #[test]
    fn a_failing_upgrade_restores_the_pre_migration_snapshot() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch(&fixture_sql("schema_v1_3.sql"))
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::MigrationFailed, "load v1.3 fixture", error)
                })?;
            Ok(())
        })
        .expect("load fixture");
        let version_before = db.schema_version().expect("version");
        let tables_before = db.table_names().expect("tables");
        assert_eq!(version_before.as_deref(), Some("1.3.0"));

        let migrations = dir.path().join("migrations");
        std::fs::create_dir_all(&migrations).expect("dir");
        for name in [
            "0001_initial.sql",
            "0002_v1_1_to_v1_2.sql",
            "0003_v1_2_to_v1_3.sql",
        ] {
            std::fs::copy(repo_migrations().join(name), migrations.join(name)).expect("copy");
        }
        std::fs::write(
            migrations.join("0004_v1_3_to_v1_4.sql"),
            "-- injected failure\nCREATE TABLE broken (id INTEGER PRIMARY KEY;\n",
        )
        .expect("write 0004");

        let err = MigrationRunner::new(&db, migrations)
            .with_backups(store.clone())
            .migrate(Some("1.4.0"))
            .expect_err("the injected failure must abort the upgrade");
        assert_eq!(err.code(), DbErrorCode::MigrationFailed);
        assert!(
            err.message().contains("restored snapshot"),
            "a populated database must be restored from its pre-migration snapshot, got: {}",
            err.message()
        );
        assert!(
            err.message().contains("cleared the marker"),
            "a verified restore must clear the unstartable marker, got: {}",
            err.message()
        );

        // The output contract for the populated path: version and table set are
        // exactly what they were before the failed upgrade.
        assert_eq!(db.schema_version().expect("version"), version_before);
        assert_eq!(db.table_names().expect("tables"), tables_before);
        assert!(!db.is_marked_unstartable());
        // The restored database is healthy enough for a normal start.
        Db::open(&DbConfig::new(db.path())).expect("restored database opens");
    }

    #[test]
    fn a_failing_self_transacting_migration_is_rolled_back() {
        // `apply_one` is called directly so the rollback branch is observable:
        // going through `migrate` would run recovery, which replaces the database
        // and would hide whether the script-opened transaction was closed.
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let file = MigrationFile {
            version: 4,
            name: "v1_3_to_v1_4".to_string(),
            file_name: "0004_v1_3_to_v1_4.sql".to_string(),
            checksum: "sha256:test".to_string(),
            applies_from: Some("1.3.0".to_string()),
            target_version: "1.4.0".to_string(),
            sql: "PRAGMA foreign_keys = ON;\n\
                  BEGIN IMMEDIATE;\n\
                  CREATE TABLE partial (id INTEGER PRIMARY KEY);\n\
                  CREATE TABLE broken (id INTEGER PRIMARY KEY;\n"
                .to_string(),
        };

        let err = runner(&db, &store)
            .apply_one(&file)
            .expect_err("the syntax error must fail");
        assert_eq!(err.code(), DbErrorCode::MigrationFailed);
        // The script's own transaction must be closed again, and its partial
        // DDL must be gone rather than committed or left pending.
        assert!(
            db.with(|connection| Ok(connection.is_autocommit()))
                .expect("autocommit"),
            "a failed self-transacting migration must not leave an open transaction"
        );
        assert!(
            !db.table_names()
                .expect("tables")
                .iter()
                .any(|name| name == "partial"),
            "rollback must drop the table the script created before failing"
        );
    }

    #[test]
    fn migration_bodies_cannot_override_foreign_key_off() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let migrations = dir.path().join("migrations");
        std::fs::create_dir_all(&migrations).expect("dir");
        std::fs::write(
            migrations.join("0001_initial.sql"),
            "CREATE TABLE IF NOT EXISTS schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\
             INSERT OR REPLACE INTO schema_meta(key, value) VALUES ('schema_version', '1.2.0');\
             CREATE TABLE parent (id INTEGER PRIMARY KEY);\
             CREATE TABLE child (id INTEGER PRIMARY KEY, parent_id INTEGER REFERENCES parent(id));\
             INSERT INTO parent (id) VALUES (1);\
             INSERT INTO child (id, parent_id) VALUES (1, 1);",
        )
        .expect("write 0001");
        // A body that re-enables enforcement before its own BEGIN, exactly like
        // 0002/0003/0004. If that were honoured, the DELETE would fail with a
        // FOREIGN KEY constraint error inside the migration; the runner must keep
        // enforcement OFF and catch the orphan with the post-commit check.
        std::fs::write(
            migrations.join("0003_v1_2_to_v1_3.sql"),
            "PRAGMA foreign_keys = ON;\n\
             BEGIN IMMEDIATE;\n\
             DELETE FROM parent WHERE id = 1;\n\
             COMMIT;\n",
        )
        .expect("write 0003");

        let err = MigrationRunner::new(&db, migrations)
            .with_backups(store.clone())
            .migrate(Some("1.3.0"))
            .expect_err("the orphan must fail the post-commit check");
        assert_eq!(err.code(), DbErrorCode::PostCheckFailed);
        assert!(
            err.message()
                .contains("foreign_key_check reported 1 violation"),
            "the DELETE must have run with enforcement off and the check must run \
             before enforcement is restored; got: {}",
            err.message()
        );
        assert!(db.is_marked_unstartable());
    }

    /// A two-step synthetic chain: bootstrap at 1.2.0, then one additive
    /// migration to 1.3.0. Small enough to read, and it has a real foreign key,
    /// which is all the post-check cares about.
    fn write_bootstrap(migrations: &Path, rows: &str) {
        std::fs::write(
            migrations.join("0001_initial.sql"),
            format!(
                "CREATE TABLE IF NOT EXISTS schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\
                 INSERT OR REPLACE INTO schema_meta(key, value) VALUES ('schema_version', '1.2.0');\
                 CREATE TABLE parent (id INTEGER PRIMARY KEY);\
                 CREATE TABLE child (id INTEGER PRIMARY KEY, parent_id INTEGER REFERENCES parent(id));\
                 {rows}"
            ),
        )
        .expect("write 0001");
    }

    fn add_additive_migration(migrations: &Path) {
        std::fs::write(
            migrations.join("0003_v1_2_to_v1_3.sql"),
            "BEGIN IMMEDIATE;\n\
             ALTER TABLE child ADD COLUMN note TEXT;\n\
             INSERT OR REPLACE INTO schema_meta(key, value) VALUES ('schema_version', '1.3.0');\n\
             COMMIT;\n",
        )
        .expect("write 0003");
    }

    #[test]
    fn a_pre_existing_dangling_reference_does_not_freeze_later_upgrades() {
        // The regression this guards: on 2026-12-23 a real install carried one
        // hand-inserted `cli_installations` row pointing at a scan run that never
        // existed. An absolute foreign_key_check made every future upgrade fail,
        // the recovery path restored the snapshot, and the app sat on 1.4.0
        // forever while the UI showed DB_MIGRATION_POSTCHECK_FAILED.
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let migrations = dir.path().join("migrations");
        std::fs::create_dir_all(&migrations).expect("dir");
        write_bootstrap(&migrations, "INSERT INTO parent (id) VALUES (1);");
        MigrationRunner::new(&db, migrations.clone())
            .with_backups(store.clone())
            .migrate(Some("1.2.0"))
            .expect("bootstrap");

        // The damage predates this run. Enforcement has to be off to create it,
        // which is exactly how the real row got in (written by a fixture script).
        db.set_foreign_keys(false).expect("fk off");
        db.with(|connection| {
            connection
                .execute("INSERT INTO child (id, parent_id) VALUES (2, 99)", [])
                .map_err(|error| DbError::sqlite(DbErrorCode::MigrationFailed, "dirty row", error))
        })
        .expect("insert dangling row");
        db.set_foreign_keys(true).expect("fk on");
        assert_eq!(db.foreign_key_violations().expect("fk"), 1);

        add_additive_migration(&migrations);
        let report = MigrationRunner::new(&db, migrations)
            .with_backups(store.clone())
            .migrate(Some("1.3.0"))
            .expect("an old dangling reference must not block a purely additive upgrade");

        assert_eq!(report.schema_version.as_deref(), Some("1.3.0"));
        assert_eq!(applied_versions(&report), vec![3]);
        assert_eq!(
            report.tolerated_foreign_key_violations.len(),
            1,
            "the carried-over violation must be reported, not silently dropped"
        );
        let tolerated = &report.tolerated_foreign_key_violations[0];
        assert_eq!(tolerated.table, "child");
        assert_eq!(tolerated.parent, "parent");
        assert!(
            tolerated.describe().contains("child.rowid="),
            "the report must name the row an operator has to fix: {}",
            tolerated.describe()
        );
        assert_eq!(
            db.foreign_key_violations().expect("fk"),
            1,
            "tolerated means carried over, not repaired"
        );
        assert!(!db.is_marked_unstartable());
        // Enforcement is restored only after the check ran; a tolerated violation
        // must not leave the connection with foreign keys off.
        let foreign_keys: i64 = db
            .with(|connection| {
                connection
                    .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                    .map_err(|error| DbError::sqlite(DbErrorCode::PostCheckFailed, "pragma", error))
            })
            .expect("pragma");
        assert_eq!(foreign_keys, 1);
    }

    #[test]
    fn a_violation_introduced_by_the_migration_still_fails_the_post_check() {
        // The baseline must not become a blanket waiver: a migration that adds a
        // dangling reference has to fail even when the database already had one.
        // Both violations share the identity `(child, parent, 0)`, so this also
        // checks that the comparison counts multiplicity instead of comparing
        // sets, and that the reported row is the new one (rowid 2), not the
        // pre-existing row (rowid 3) that merely shares its identity.
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let migrations = dir.path().join("migrations");
        std::fs::create_dir_all(&migrations).expect("dir");
        write_bootstrap(
            &migrations,
            "INSERT INTO parent (id) VALUES (1);\
             INSERT INTO parent (id) VALUES (2);\
             INSERT INTO child (id, parent_id) VALUES (1, 1);\
             INSERT INTO child (id, parent_id) VALUES (2, 2);",
        );
        MigrationRunner::new(&db, migrations.clone())
            .with_backups(store.clone())
            .migrate(Some("1.2.0"))
            .expect("bootstrap");

        db.set_foreign_keys(false).expect("fk off");
        db.with(|connection| {
            connection
                .execute("INSERT INTO child (id, parent_id) VALUES (3, 99)", [])
                .map_err(|error| DbError::sqlite(DbErrorCode::MigrationFailed, "dirty row", error))
        })
        .expect("insert dangling row");
        db.set_foreign_keys(true).expect("fk on");

        std::fs::write(
            migrations.join("0003_v1_2_to_v1_3.sql"),
            "PRAGMA foreign_keys = ON;\n\
             BEGIN IMMEDIATE;\n\
             DELETE FROM parent WHERE id = 2;\n\
             COMMIT;\n",
        )
        .expect("write 0003");

        let err = MigrationRunner::new(&db, migrations)
            .with_backups(store.clone())
            .migrate(Some("1.3.0"))
            .expect_err("a newly introduced orphan must fail the post-check");
        assert_eq!(err.code(), DbErrorCode::PostCheckFailed);
        assert!(
            err.message().contains(
                "2 violation(s), 1 of them new since the pre-migration baseline \
                 (1 pre-existing tolerated)"
            ),
            "the message must separate old damage from new damage; got: {}",
            err.message()
        );
        assert!(
            err.message().contains("child.rowid=2 -> parent"),
            "the new violation must be named; got: {}",
            err.message()
        );
        // Fail closed end to end: the additive column is gone and the database is
        // back at 1.2.0, restored from the snapshot taken before the run.
        assert_eq!(
            db.schema_version().expect("version").as_deref(),
            Some("1.2.0")
        );
        assert!(err.message().contains("restored snapshot"));
    }

    #[test]
    fn a_migration_without_a_backup_store_is_refused_once_data_exists() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        // Byte-identical copy of the real 0001, so the ledger checksum matches and
        // the run reaches the backup guard instead of tripping the checksum guard.
        let first_only = dir.path().join("first-only");
        std::fs::create_dir_all(&first_only).expect("dir");
        std::fs::copy(
            repo_migrations().join("0001_initial.sql"),
            first_only.join("0001_initial.sql"),
        )
        .expect("copy 0001");
        MigrationRunner::new(&db, first_only)
            .with_backups(store.clone())
            .migrate(Some("1.2.0"))
            .expect("bootstrap");
        assert!(db.has_user_tables().expect("tables"));

        let err = MigrationRunner::new(&db, repo_migrations())
            .migrate(Some("1.8.0"))
            .expect_err("must refuse to upgrade without a snapshot");
        assert_eq!(err.code(), DbErrorCode::BackupFailed);
        assert!(err.message().contains("README.md"));
    }

    #[test]
    fn upgrading_a_populated_database_snapshots_it_first() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let fixture = fixture_sql("schema_v1_3.sql");
        db.with(|connection| {
            connection.execute_batch(&fixture).map_err(|error| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "load v1.3 fixture", error)
            })
        })
        .expect("load fixture");

        let report = runner(&db, &store)
            .migrate(Some("1.8.0"))
            .expect("upgrade V1.3 database");

        assert_eq!(applied_versions(&report), vec![4, 5, 6, 7, 8]);
        let snapshot = report
            .pre_migration_backup
            .expect("snapshot before upgrade");
        assert_eq!(snapshot.metadata.schema_version.as_deref(), Some("1.3.0"));
        // The snapshot must be restorable, not just present.
        let outcome = store
            .restore(
                &db,
                &snapshot.id,
                snapshot.metadata.schema_version.as_deref(),
            )
            .expect("restore the pre-upgrade snapshot");
        assert_eq!(outcome.restored.id, snapshot.id);
        assert_eq!(
            db.schema_version().expect("version").as_deref(),
            Some("1.3.0")
        );
    }

    /// M0 D4 (PLAN-001 §2): the persistence substrate must keep a written
    /// work_item / host_session / artifact row across a full close+reopen.
    /// Uses a real file DB and the real published migrations; work_items and
    /// artifacts need a parent project row, so the fixture writes one too.
    #[test]
    fn m0_d4_written_rows_survive_a_full_close_and_reopen() {
        let dir = TempDir::new();
        let path = dir.path().join("maestro.db");
        let now = "2026-12-16T00:00:00Z";

        {
            let (db, store) = fixture(dir.path());
            runner(&db, &store)
                .migrate(Some("1.8.0"))
                .expect("migrate fresh database");
            db.with_mut(|connection| {
                connection
                    .execute(
                        "INSERT INTO projects (project_id, name, workspace_root, created_at, updated_at) \
                         VALUES ('p-d4', 'D4 fixture', '/tmp', ?1, ?1)",
                        rusqlite::params![now],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert project", e))?;
                connection
                    .execute(
                        "INSERT INTO work_items (work_item_id, project_id, title, status, created_at, updated_at) \
                         VALUES ('wi-d4', 'p-d4', 'D4 restart check', 'draft', ?1, ?1)",
                        rusqlite::params![now],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert work_item", e))?;
                connection
                    .execute(
                        "INSERT INTO artifacts (artifact_id, project_id, artifact_type, name, uri, content_hash, created_at) \
                         VALUES ('art-d4', 'p-d4', 'note', 'D4 note', 'file:///tmp/d4', 'sha256:d4', ?1)",
                        rusqlite::params![now],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert artifact", e))?;
                // host_session_bindings sits behind a foreign-key chain:
                // employee_profiles + work_items -> employee_sessions, and
                // cli_installations -> host_session_bindings. Build the minimal
                // valid parents so the third M0 table is exercised for real.
                connection
                    .execute(
                        "INSERT INTO employee_profiles (employee_id, display_name, created_at, updated_at) \
                         VALUES ('emp-d4', 'D4 employee', ?1, ?1)",
                        rusqlite::params![now],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert employee", e))?;
                connection
                    .execute(
                        "INSERT INTO cli_installations (installation_id, cli_kind, display_name, executable_path, fingerprint, created_at, updated_at) \
                         VALUES ('inst-d4', 'codebuddy', 'codebuddy', '/tmp/codebuddy', 'fp-d4', ?1, ?1)",
                        rusqlite::params![now],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert installation", e))?;
                connection
                    .execute(
                        "INSERT INTO employee_sessions (employee_session_id, employee_id, project_id, scope_type, work_item_id, logical_context_key, created_at) \
                         VALUES ('es-d4', 'emp-d4', 'p-d4', 'work_item', 'wi-d4', 'work-item:wi-d4', ?1)",
                        rusqlite::params![now],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert employee_session", e))?;
                connection
                    .execute(
                        "INSERT INTO host_session_bindings (binding_id, employee_session_id, cli_installation_id, cli_fingerprint, adapter_id, protocol_version, host_session_id, working_directory, created_at) \
                         VALUES ('hb-d4', 'es-d4', 'inst-d4', 'fp-d4', 'acp', '1.0', 'host-d4', '/tmp', ?1)",
                        rusqlite::params![now],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert host_session_binding", e))?;
                Ok(())
            })
            .expect("write fixture rows");
        } // Db dropped: connection closed, WAL checkpointed on last close.

        // Reopen the same file with a fresh connection and read the rows back.
        let reopened = Db::open(&DbConfig::new(&path)).expect("reopen database");
        assert_eq!(
            reopened.schema_version().expect("version").as_deref(),
            Some("1.8.0"),
            "schema version must survive the restart"
        );
        let title: String = reopened
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT title FROM work_items WHERE work_item_id = 'wi-d4'",
                        [],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read work_item", e))
            })
            .expect("work_item row survived close+reopen");
        assert_eq!(title, "D4 restart check");
        let artifact_name: String = reopened
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT name FROM artifacts WHERE artifact_id = 'art-d4'",
                        [],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read artifact", e))
            })
            .expect("artifact row survived close+reopen");
        assert_eq!(artifact_name, "D4 note");
        let host_session_id: String = reopened
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT host_session_id FROM host_session_bindings WHERE binding_id = 'hb-d4'",
                        [],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read host_session_binding", e))
            })
            .expect("host_session_binding row survived close+reopen");
        assert_eq!(host_session_id, "host-d4");
    }
}
