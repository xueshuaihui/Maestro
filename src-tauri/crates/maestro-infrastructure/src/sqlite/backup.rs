//! Consistent snapshots and restores.
//!
//! **A backup is not a file copy.** Under WAL, committed rows can still live only
//! in the `-wal` sidecar until a checkpoint. Measured on this workspace: right
//! after two inserts the main `.db` file was 4096 bytes while the snapshot taken
//! through the online backup API was 24576 bytes. Copying the `.db` file alone
//! therefore produces a file that opens fine and is silently missing data — the
//! worst possible failure mode for a recovery path.
//!
//! Both directions use the online backup API: snapshots are written *out* to a
//! sidecar-free file, and restores are copied *in* over the live connection. That
//! avoids swapping files underneath an open connection while `-wal`/`-shm` exist,
//! which is the other way to corrupt a database. A read-only open of a snapshot
//! can still leave empty `-wal`/`-shm` files next to it; `create_with_id` and
//! `restore` remove them, because the backup store must not accumulate files
//! that are not part of a snapshot.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};

use super::{sha256_hex, Db, DbError, DbErrorCode};

/// Pages copied per backup step.
///
/// `run_to_completion` loops until the copy is finished, so this only bounds how
/// much work happens between pause points. It must be positive: rusqlite rejects
/// a non-positive step with "pages_per_step must be positive".
const PAGES_PER_STEP: i32 = 64;
/// Metadata sidecar suffix.
const METADATA_SUFFIX: &str = ".meta";
/// Snapshot file suffix.
const SNAPSHOT_SUFFIX: &str = ".db";

/// A validated backup identifier.
///
/// Ids become file names, so the charset is restricted and `..` is rejected
/// outright rather than sanitised: a caller that builds an id from user input
/// must not be able to steer the write outside the backup directory.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BackupId(String);

impl BackupId {
    pub fn new(value: impl Into<String>) -> Result<Self, DbError> {
        let value = value.into();
        let charset_ok = !value.is_empty()
            && value.len() <= 128
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !charset_ok {
            return Err(DbError::new(
                DbErrorCode::BackupFailed,
                format!("invalid backup id {value:?}: use [A-Za-z0-9._-], at most 128 chars"),
            ));
        }
        if value.contains("..") || value.starts_with('.') {
            return Err(DbError::new(
                DbErrorCode::BackupFailed,
                format!("invalid backup id {value:?}: path traversal is not a backup id"),
            ));
        }
        Ok(Self(value))
    }

    /// Mint an id from the schema version and the current clock.
    pub fn generate(schema_version: Option<&str>) -> Self {
        let tag = schema_version
            .unwrap_or("unversioned")
            .replace('.', "_")
            .replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', "");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        Self(format!("backup-v{tag}-{nanos}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for BackupId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Everything needed to audit a snapshot later, stored next to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupMetadata {
    pub backup_id: String,
    pub schema_version: Option<String>,
    pub created_at_utc: String,
    /// SHA-256 of the source database path string.
    ///
    /// The digest is recorded instead of the path so a backup taken from a
    /// developer machine does not leak an absolute filesystem path into files
    /// that may be attached to an issue or a bug report.
    pub source_digest: String,
    pub source_bytes: u64,
    pub snapshot_bytes: u64,
    pub snapshot_sha256: String,
}

impl BackupMetadata {
    fn render(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "backup_id={}", self.backup_id);
        let _ = writeln!(
            out,
            "schema_version={}",
            self.schema_version.as_deref().unwrap_or("")
        );
        let _ = writeln!(out, "created_at_utc={}", self.created_at_utc);
        let _ = writeln!(out, "source_digest={}", self.source_digest);
        let _ = writeln!(out, "source_bytes={}", self.source_bytes);
        let _ = writeln!(out, "snapshot_bytes={}", self.snapshot_bytes);
        let _ = writeln!(out, "snapshot_sha256={}", self.snapshot_sha256);
        out
    }

    fn parse(text: &str, expected_id: &BackupId) -> Result<Self, DbError> {
        let mut backup_id = None;
        let mut schema_version = None;
        let mut created_at_utc = None;
        let mut source_digest = None;
        let mut source_bytes = None;
        let mut snapshot_bytes = None;
        let mut snapshot_sha256 = None;

        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "backup_id" => backup_id = Some(value.trim().to_string()),
                "schema_version" => {
                    let value = value.trim();
                    schema_version = if value.is_empty() {
                        None
                    } else {
                        Some(value.to_string())
                    };
                }
                "created_at_utc" => created_at_utc = Some(value.trim().to_string()),
                "source_digest" => source_digest = Some(value.trim().to_string()),
                "source_bytes" => source_bytes = value.trim().parse::<u64>().ok(),
                "snapshot_bytes" => snapshot_bytes = value.trim().parse::<u64>().ok(),
                "snapshot_sha256" => snapshot_sha256 = Some(value.trim().to_string()),
                // Unknown keys are ignored so a future metadata field does not
                // make old snapshots unreadable.
                _ => {}
            }
        }

        let missing = |field: &str| {
            DbError::new(
                DbErrorCode::BackupFailed,
                format!("snapshot {expected_id} metadata is missing `{field}`"),
            )
        };

        let parsed = Self {
            backup_id: backup_id.ok_or_else(|| missing("backup_id"))?,
            schema_version,
            created_at_utc: created_at_utc.ok_or_else(|| missing("created_at_utc"))?,
            source_digest: source_digest.ok_or_else(|| missing("source_digest"))?,
            source_bytes: source_bytes.ok_or_else(|| missing("source_bytes"))?,
            snapshot_bytes: snapshot_bytes.ok_or_else(|| missing("snapshot_bytes"))?,
            snapshot_sha256: snapshot_sha256.ok_or_else(|| missing("snapshot_sha256"))?,
        };
        if parsed.backup_id != expected_id.as_str() {
            return Err(DbError::new(
                DbErrorCode::BackupFailed,
                format!(
                    "snapshot {expected_id} metadata claims to be {}",
                    parsed.backup_id
                ),
            ));
        }
        Ok(parsed)
    }
}

/// A snapshot plus its sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRecord {
    pub id: BackupId,
    pub snapshot_path: PathBuf,
    pub metadata_path: PathBuf,
    pub metadata: BackupMetadata,
}

/// Result of a restore: what came back, and the safety snapshot taken first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreOutcome {
    pub restored: BackupRecord,
    pub pre_restore: BackupRecord,
}

/// A directory of snapshots.
#[derive(Debug, Clone)]
pub struct BackupStore {
    dir: PathBuf,
}

impl BackupStore {
    pub fn new(dir: impl Into<PathBuf>) -> Result<Self, DbError> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir).map_err(|error| {
            DbError::new(
                DbErrorCode::BackupFailed,
                format!("cannot create backup directory {}: {error}", dir.display()),
            )
        })?;
        Ok(Self { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn snapshot_path(&self, id: &BackupId) -> PathBuf {
        self.dir.join(format!("{}{SNAPSHOT_SUFFIX}", id.as_str()))
    }

    pub fn metadata_path(&self, id: &BackupId) -> PathBuf {
        self.dir.join(format!("{}{METADATA_SUFFIX}", id.as_str()))
    }

    /// Take a snapshot with a freshly minted id.
    pub fn create(&self, db: &Db) -> Result<BackupRecord, DbError> {
        let id = BackupId::generate(db.schema_version()?.as_deref());
        self.create_with_id(db, id)
    }

    /// Take a snapshot under an explicit id.
    ///
    /// Existing snapshots are never overwritten: a silent overwrite would destroy
    /// the very artifact someone is about to restore from.
    pub fn create_with_id(&self, db: &Db, id: BackupId) -> Result<BackupRecord, DbError> {
        let snapshot_path = self.snapshot_path(&id);
        let metadata_path = self.metadata_path(&id);
        if snapshot_path.exists() || metadata_path.exists() {
            return Err(DbError::new(
                DbErrorCode::BackupAlreadyExists,
                format!("snapshot {id} already exists in {}", self.dir.display()),
            ));
        }

        let schema_version = db.schema_version()?;
        let source_bytes = std::fs::metadata(db.path())
            .map(|meta| meta.len())
            .unwrap_or(0);

        db.with(|source| {
            let mut destination = Connection::open(&snapshot_path).map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::BackupFailed,
                    &format!("create snapshot file {}", snapshot_path.display()),
                    error,
                )
            })?;
            let backup = Backup::new(source, &mut destination).map_err(|error| {
                DbError::sqlite(DbErrorCode::BackupFailed, "start online backup", error)
            })?;
            backup
                .run_to_completion(PAGES_PER_STEP, Duration::ZERO, None)
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::BackupFailed, "run online backup", error)
                })?;
            Ok(())
        })?;
        // The destination connection was dropped with the closure; remove any
        // `-wal`/`-shm` it could have left behind so a snapshot is always a
        // single self-contained file.
        remove_snapshot_sidecars(&snapshot_path);

        let snapshot_bytes = std::fs::metadata(&snapshot_path)
            .map_err(|error| {
                DbError::new(
                    DbErrorCode::BackupFailed,
                    format!(
                        "snapshot {} was not written: {error}",
                        snapshot_path.display()
                    ),
                )
            })?
            .len();
        if snapshot_bytes == 0 {
            return Err(DbError::new(
                DbErrorCode::BackupFailed,
                format!("snapshot {} is empty", snapshot_path.display()),
            ));
        }

        let bytes = read_file(&snapshot_path)?;
        let metadata = BackupMetadata {
            backup_id: id.as_str().to_string(),
            schema_version,
            created_at_utc: iso8601_utc(now_unix_seconds()),
            source_digest: sha256_hex(db.path().to_string_lossy().as_bytes()),
            source_bytes,
            snapshot_bytes,
            snapshot_sha256: sha256_hex(&bytes),
        };
        std::fs::write(&metadata_path, metadata.render()).map_err(|error| {
            DbError::new(
                DbErrorCode::BackupFailed,
                format!("cannot write metadata {}: {error}", metadata_path.display()),
            )
        })?;

        Ok(BackupRecord {
            id,
            snapshot_path,
            metadata_path,
            metadata,
        })
    }

    /// Read a snapshot's record and verify it still matches its own metadata.
    ///
    /// The checksum is recomputed on every load, so a snapshot that was truncated
    /// or edited after the fact is rejected before it can overwrite a live
    /// database.
    pub fn load(&self, id: &BackupId) -> Result<BackupRecord, DbError> {
        let snapshot_path = self.snapshot_path(id);
        let metadata_path = self.metadata_path(id);
        if !snapshot_path.exists() || !metadata_path.exists() {
            return Err(DbError::new(
                DbErrorCode::BackupNotFound,
                format!("no snapshot {id} in {}", self.dir.display()),
            ));
        }
        let text = read_file(&metadata_path)?;
        let text = String::from_utf8(text).map_err(|error| {
            DbError::new(
                DbErrorCode::BackupFailed,
                format!("metadata {} is not UTF-8: {error}", metadata_path.display()),
            )
        })?;
        let metadata = BackupMetadata::parse(&text, id)?;

        let bytes = read_file(&snapshot_path)?;
        let actual = sha256_hex(&bytes);
        if actual != metadata.snapshot_sha256 {
            return Err(DbError::new(
                DbErrorCode::BackupFailed,
                format!(
                    "snapshot {id} checksum mismatch: recorded {}, actual {}",
                    metadata.snapshot_sha256, actual
                ),
            ));
        }
        Ok(BackupRecord {
            id: id.clone(),
            snapshot_path,
            metadata_path,
            metadata,
        })
    }

    /// Restore a snapshot into the live database.
    ///
    /// Order matters: the snapshot and its version are verified first, then a
    /// safety snapshot of the current state is taken, and only then is anything
    /// written. **From the moment the copy starts the live database may already
    /// hold pages of the requested snapshot**, so every failure after that point
    /// fails closed: the safety snapshot is copied back and its version proven,
    /// and if that cannot be proven the database is explicitly marked
    /// unstartable. A restore therefore either succeeds or leaves the
    /// pre-restore state; it never returns an error with a silently replaced live
    /// database.
    ///
    /// A verified restore clears the `.unstartable` marker: that is the
    /// documented way out of the fail-closed state.
    pub fn restore(
        &self,
        db: &Db,
        id: &BackupId,
        expected_schema_version: Option<&str>,
    ) -> Result<RestoreOutcome, DbError> {
        let record = self.load(id)?;
        if let Some(expected) = expected_schema_version {
            if record.metadata.schema_version.as_deref() != Some(expected) {
                return Err(DbError::new(
                    DbErrorCode::RestoreVersionMismatch,
                    format!(
                        "snapshot {id} holds schema version {:?}, caller expects {expected}",
                        record.metadata.schema_version
                    ),
                ));
            }
        }

        let pre_restore = self.create(db)?;
        // Everything below can modify the live database, so a plain `?` is not
        // allowed here: a failed copy or a failed post-copy read must roll back to
        // the safety snapshot, or mark the database unstartable (`fail_closed`).
        //
        // A snapshot is sidecar-free by construction, so a `-wal`/`-shm` next to
        // it is residue from an earlier read-only open; SQLite must not be given
        // a chance to read it as snapshot data.
        remove_snapshot_sidecars(&record.snapshot_path);
        let copied = copy_snapshot_into(db, &record.snapshot_path);
        // The read-only source connection is closed again by now, and the open
        // can itself create empty sidecars; remove them rather than leave them in
        // the backup store.
        remove_snapshot_sidecars(&record.snapshot_path);
        if let Err(error) = copied {
            let detail =
                format!("copying snapshot {id} into the live database failed part-way: {error}");
            return Err(fail_closed(db, &pre_restore, &detail));
        }

        let observed = match db.schema_version() {
            Ok(observed) => observed,
            Err(error) => {
                let detail =
                    format!("after restoring {id} the schema version could not be read: {error}");
                return Err(fail_closed(db, &pre_restore, &detail));
            }
        };
        if observed != record.metadata.schema_version {
            let detail = format!(
                "after restoring {id} the schema version is {observed:?}, \
                 expected {:?}",
                record.metadata.schema_version
            );
            return Err(fail_closed(db, &pre_restore, &detail));
        }

        // The copy is complete and verified, so re-enable enforcement and clear
        // the fail-closed marker. Those steps can still fail, and the live
        // database already holds the requested snapshot by then; returning that
        // error directly would again report a failure with a replaced live
        // database, so it goes through the same fail-closed handling.
        if let Err(error) = db
            .set_foreign_keys(true)
            .and_then(|_| db.clear_unstartable())
        {
            let detail = format!(
                "snapshot {id} was copied but the restored database could not be finalised: \
                 {error}"
            );
            return Err(fail_closed(db, &pre_restore, &detail));
        }

        Ok(RestoreOutcome {
            restored: record,
            pre_restore,
        })
    }
}

/// Undo a restore failure after the live database may have been overwritten.
///
/// Re-applies the automatic pre-restore safety snapshot and proves the schema
/// version is back. If that cannot be proven — the rollback copy failed or the
/// version does not match — the database is marked unstartable with
/// `DB_RESTORE_FAILED` instead of being returned to the caller in an undefined
/// state. Always returns an error: it only runs on a failure path.
fn fail_closed(db: &Db, pre_restore: &BackupRecord, detail: &str) -> DbError {
    remove_snapshot_sidecars(&pre_restore.snapshot_path);
    let rollback = copy_snapshot_into(db, &pre_restore.snapshot_path);
    remove_snapshot_sidecars(&pre_restore.snapshot_path);

    if rollback.is_ok() {
        if let Ok(observed) = db.schema_version() {
            if observed == pre_restore.metadata.schema_version {
                return DbError::new(
                    DbErrorCode::RestoreFailed,
                    format!(
                        "{detail}; the live database was rolled back to the safety snapshot {} \
                         and is unchanged",
                        pre_restore.id
                    ),
                );
            }
        }
    }

    let rollback_detail = match rollback {
        Ok(()) => format!(
            "the safety snapshot {} was re-applied but its schema version could not be proven",
            pre_restore.id
        ),
        Err(error) => format!(
            "rolling back to the safety snapshot {} failed: {error}",
            pre_restore.id
        ),
    };
    let state = mark_unstartable_or_report(db, &format!("{detail}; {rollback_detail}"));
    DbError::new(
        DbErrorCode::RestoreFailed,
        format!("{detail}; {rollback_detail}; {state}"),
    )
}

/// Mark the live database unstartable, reporting rather than hiding a failure.
fn mark_unstartable_or_report(db: &Db, detail: &str) -> String {
    match db.mark_unstartable(DbErrorCode::RestoreFailed, detail) {
        Ok(()) => "the live database was marked unstartable".to_string(),
        Err(error) => format!("the unstartable marker could not be written either: {error}"),
    }
}

/// Copy a snapshot file into the live database through the online backup API.
fn copy_snapshot_into(db: &Db, snapshot_path: &Path) -> Result<(), DbError> {
    db.with_mut(|destination| {
        let source = Connection::open_with_flags(snapshot_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| {
            DbError::sqlite(
                DbErrorCode::RestoreFailed,
                &format!("open snapshot {}", snapshot_path.display()),
                error,
            )
        })?;
        let backup = Backup::new(&source, destination)
            .map_err(|error| DbError::sqlite(DbErrorCode::RestoreFailed, "start restore", error))?;
        backup
            .run_to_completion(PAGES_PER_STEP, Duration::ZERO, None)
            .map_err(|error| DbError::sqlite(DbErrorCode::RestoreFailed, "run restore", error))?;
        Ok(())
    })
}

/// Remove the `-wal`/`-shm` files a read-only open may leave next to a snapshot.
///
/// Best effort by design: "not found" is the normal case, and failing to remove
/// an empty sidecar must not fail a correct restore. The sidecars never carry
/// snapshot data — the backup API writes every page into the main file — so
/// removing them cannot lose a committed row.
fn remove_snapshot_sidecars(snapshot_path: &Path) {
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = snapshot_path.as_os_str().to_os_string();
        sidecar.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(sidecar));
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, DbError> {
    std::fs::read(path).map_err(|error| {
        DbError::new(
            DbErrorCode::BackupFailed,
            format!("cannot read {}: {error}", path.display()),
        )
    })
}

fn now_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// Current time as `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn now_iso8601() -> String {
    iso8601_utc(now_unix_seconds())
}

/// Render a Unix timestamp as `YYYY-MM-DDTHH:MM:SSZ`.
///
/// Hand-rolled on purpose: metadata needs one timestamp format, and pulling a
/// date/time crate in for that would be a dependency the task does not need.
fn iso8601_utc(unix_seconds: u64) -> String {
    let days = i64::try_from(unix_seconds / 86_400).unwrap_or(0);
    let seconds_of_day = unix_seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds_of_day / 3_600,
        (seconds_of_day % 3_600) / 60,
        seconds_of_day % 60
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian civil date.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    if month <= 2 {
        year += 1;
    }
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sqlite::test_support::TempDir;
    use crate::sqlite::DbConfig;

    fn fixture(dir: &Path) -> (Db, BackupStore) {
        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("db");
        let store = BackupStore::new(dir.join("backups")).expect("store");
        (db, store)
    }

    #[test]
    fn iso8601_matches_known_instants() {
        assert_eq!(iso8601_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        // Leap day is the case a naive 365-day implementation gets wrong.
        assert_eq!(iso8601_utc(1_709_164_800), "2024-02-29T00:00:00Z");
    }

    #[test]
    fn backup_ids_reject_path_traversal_and_separators() {
        assert!(BackupId::new("../escape").is_err());
        assert!(BackupId::new("a/b").is_err());
        assert!(BackupId::new("a\\b").is_err());
        assert!(BackupId::new("").is_err());
        assert!(BackupId::new(".hidden").is_err());
        assert!(BackupId::new("backup-v1_4_0-123").is_ok());
    }

    #[test]
    fn snapshot_round_trips_through_metadata() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT);")
                .expect("ddl");
            connection
                .execute("INSERT INTO t (name) VALUES ('kept')", [])
                .expect("insert");
            Ok(())
        })
        .expect("work");

        let record = store.create(&db).expect("snapshot");
        assert!(record.snapshot_path.exists());
        assert!(record.metadata_path.exists());
        assert!(record.metadata.snapshot_bytes > 0);
        assert_eq!(record.metadata.snapshot_sha256.len(), 64);

        let loaded = store.load(&record.id).expect("load");
        assert_eq!(loaded.metadata, record.metadata);
    }

    #[test]
    fn snapshot_ids_are_never_overwritten() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let first = store.create(&db).expect("first");
        let err = store
            .create_with_id(&db, first.id.clone())
            .expect_err("refuse");
        assert_eq!(err.code(), DbErrorCode::BackupAlreadyExists);
    }

    #[test]
    fn a_tampered_snapshot_is_rejected_before_it_is_used() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let record = store.create(&db).expect("snapshot");
        let mut bytes = std::fs::read(&record.snapshot_path).expect("read");
        bytes.extend_from_slice(b"tampered");
        std::fs::write(&record.snapshot_path, bytes).expect("write");

        let err = store.load(&record.id).expect_err("must reject");
        assert_eq!(err.code(), DbErrorCode::BackupFailed);
        assert!(err.message().contains("checksum"));
    }

    #[test]
    fn restoring_a_missing_snapshot_reports_not_found() {
        let dir = TempDir::new();
        let (_db, store) = fixture(dir.path());
        let id = BackupId::new("backup-v0-0").expect("id");
        let err = store.load(&id).expect_err("missing");
        assert_eq!(err.code(), DbErrorCode::BackupNotFound);
    }

    fn count_rows(path: &Path, table: &str) -> i64 {
        // A plain open (not read-only) so SQLite can create the `-shm`/`-wal`
        // sidecars it needs for a WAL-mode file.
        let connection = Connection::open(path).expect("open snapshot");
        connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap_or(0)
    }

    #[test]
    fn a_file_copy_loses_what_the_backup_api_keeps() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT);")
                .expect("ddl");
            connection
                .execute("INSERT INTO t (name) VALUES ('survives')", [])
                .expect("insert");
            Ok(())
        })
        .expect("work");

        let record = store.create(&db).expect("snapshot");

        // Exactly what a "just copy the .db file" backup does. The connection is
        // still open, so the committed row has not been checkpointed out of the
        // WAL yet and this copy cannot contain it.
        let naive = dir.path().join("naive-copy.db");
        std::fs::copy(db.path(), &naive).expect("copy");

        let api_rows = count_rows(&record.snapshot_path, "t");
        let naive_rows = count_rows(&naive, "t");
        assert_eq!(
            api_rows, 1,
            "the online backup must contain the committed row"
        );
        assert_eq!(
            naive_rows, 0,
            "a plain file copy must not be treated as a backup: this is the whole reason \
             the task uses the online backup API"
        );
    }

    #[test]
    fn restore_brings_back_a_deleted_row() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT);")
                .expect("ddl");
            connection
                .execute("INSERT INTO t (name) VALUES ('kept')", [])
                .expect("insert");
            Ok(())
        })
        .expect("work");

        let record = store.create(&db).expect("snapshot");
        db.with(|connection| {
            connection.execute("DELETE FROM t", []).expect("delete");
            Ok(())
        })
        .expect("work");
        assert_eq!(count_rows(db.path(), "t"), 0);

        let outcome = store
            .restore(&db, &record.id, record.metadata.schema_version.as_deref())
            .expect("restore");
        assert_eq!(outcome.restored.id, record.id);
        // A restore must always leave a way back.
        assert!(outcome.pre_restore.snapshot_path.exists());
        assert_eq!(count_rows(db.path(), "t"), 1);
        // A read-only open of a WAL-mode snapshot can leave `-wal`/`-shm`
        // sidecars; the restore path must clean them up instead of writing
        // unexplained files into the backup store.
        for suffix in ["-wal", "-shm"] {
            let mut sidecar = record.snapshot_path.as_os_str().to_os_string();
            sidecar.push(suffix);
            assert!(
                !PathBuf::from(sidecar).exists(),
                "restore left a snapshot sidecar behind"
            );
        }
    }

    #[test]
    fn a_stale_snapshot_sidecar_is_ignored_and_removed() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch(
                    "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT);\
                     INSERT INTO t (name) VALUES ('kept');",
                )
                .expect("ddl");
            Ok(())
        })
        .expect("work");
        let record = store.create(&db).expect("snapshot");

        // Simulates the residue the old read-only open left behind. It is not
        // part of the snapshot, so a restore must ignore it, not fail on it or
        // keep it.
        let mut stale = record.snapshot_path.as_os_str().to_os_string();
        stale.push("-wal");
        let stale = PathBuf::from(stale);
        std::fs::write(&stale, b"not a write-ahead log").expect("write residue");

        store
            .restore(&db, &record.id, record.metadata.schema_version.as_deref())
            .expect("restore ignores the stale sidecar");
        assert_eq!(count_rows(db.path(), "t"), 1);
        assert!(
            !stale.exists(),
            "restore must remove stale snapshot sidecars"
        );
    }

    #[test]
    fn a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch(
                    "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT);\
                     INSERT INTO t (name) VALUES ('kept');",
                )
                .expect("ddl");
            Ok(())
        })
        .expect("work");
        let record = store.create(&db).expect("snapshot");

        // Forge only the metadata version. The snapshot bytes and their recorded
        // checksum stay consistent, so `load` accepts the record and the lie is
        // only detectable *after* the copy has overwritten the live database —
        // exactly the window this test covers.
        let text = std::fs::read_to_string(&record.metadata_path).expect("metadata");
        assert!(text.contains("schema_version=\n"));
        std::fs::write(
            &record.metadata_path,
            text.replace("schema_version=\n", "schema_version=9.9.9\n"),
        )
        .expect("forge metadata");

        let err = store
            .restore(&db, &record.id, Some("9.9.9"))
            .expect_err("the post-check must reject the forged version");
        assert_eq!(err.code(), DbErrorCode::RestoreFailed);
        assert!(
            err.message().contains("rolled back"),
            "the failure must say the safety snapshot was re-applied: {}",
            err.message()
        );

        // The live database is back at its pre-restore state: same schema
        // version, same table set, same rows, and startable (no marker).
        assert_eq!(db.schema_version().expect("version"), None);
        assert!(db.table_names().expect("tables").contains(&"t".to_string()));
        assert!(!db.is_marked_unstartable());
        assert_eq!(count_rows(db.path(), "t"), 1);
    }

    #[test]
    fn restore_refuses_a_snapshot_whose_version_is_not_expected() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        db.with(|connection| {
            connection
                .execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY);")
                .expect("ddl");
            Ok(())
        })
        .expect("work");
        let record = store.create(&db).expect("snapshot");

        let err = store
            .restore(&db, &record.id, Some("1.4.0"))
            .expect_err("must refuse");
        assert_eq!(err.code(), DbErrorCode::RestoreVersionMismatch);
    }

    /// Point the metadata's checksum at the snapshot bytes currently on disk.
    ///
    /// Used by the fail-closed tests to make a deliberately bad snapshot pass
    /// `load` (which verifies the recorded checksum) so that the injected fault
    /// is only detectable after the copy.
    fn rewrite_recorded_snapshot_checksum(record: &BackupRecord) {
        let checksum =
            sha256_hex(&std::fs::read(&record.snapshot_path).expect("read forged snapshot"));
        let text = std::fs::read_to_string(&record.metadata_path).expect("read metadata");
        let mut rewritten = String::with_capacity(text.len());
        let mut replaced = false;
        for line in text.lines() {
            if line.starts_with("snapshot_sha256=") {
                rewritten.push_str(&format!("snapshot_sha256={checksum}\n"));
                replaced = true;
            } else {
                rewritten.push_str(line);
                rewritten.push('\n');
            }
        }
        assert!(replaced, "metadata must carry a snapshot_sha256 line");
        std::fs::write(&record.metadata_path, rewritten).expect("rewrite metadata");
    }

    #[test]
    fn a_restore_that_fails_after_replacing_the_live_database_rolls_back() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let db_path = db.path().to_path_buf();
        db.with(|connection| {
            connection
                .execute_batch(
                    "CREATE TABLE schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\
                     INSERT INTO schema_meta (key, value) VALUES ('schema_version', '1.4.0');\
                     CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT NOT NULL);\
                     INSERT INTO t (name) VALUES ('kept');",
                )
                .expect("seed the live database");
            Ok(())
        })
        .expect("seed");
        let record = store.create(&db).expect("snapshot");

        // Diverge the live database from the snapshot after the snapshot was
        // taken, so a real rollback is distinguishable from a no-op.
        db.with(|connection| {
            connection
                .execute("INSERT INTO t (name) VALUES ('live-only')", [])
                .expect("diverge the live database");
            Ok(())
        })
        .expect("diverge");
        assert_eq!(count_rows(db.path(), "t"), 2);

        // Replace the snapshot bytes with a *readable* SQLite database whose
        // `schema_meta.value` has the wrong type. `load` still accepts it because
        // the metadata checksum is rewritten to match, so the fault can only be
        // detected by the post-copy `schema_version()` read — after the copy has
        // replaced the live database. That is the exact window the defect is
        // about: the old code returned that read error with the live database
        // already replaced and no unstartable marker.
        std::fs::remove_file(&record.snapshot_path).expect("remove the original snapshot bytes");
        {
            let forged = Connection::open(&record.snapshot_path).expect("create forged snapshot");
            forged
                .execute_batch(
                    "CREATE TABLE schema_meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);\
                     INSERT INTO schema_meta (key, value) VALUES ('schema_version', 42);\
                     CREATE TABLE sentinel (id INTEGER PRIMARY KEY);",
                )
                .expect("forge snapshot content");
        }
        rewrite_recorded_snapshot_checksum(&record);

        let err = store
            .restore(&db, &record.id, Some("1.4.0"))
            .expect_err("a post-copy version read failure must not be reported as success");

        // Observable end state: the pre-restore database, not the forged snapshot
        // and not an unmarked, half-replaced live database.
        let tables = db.table_names().expect("tables after the failed restore");
        assert!(
            tables.contains(&"t".to_string()),
            "the pre-restore table must be back, got {tables:?}"
        );
        assert!(
            !tables.contains(&"sentinel".to_string()),
            "the forged snapshot must not remain in the live database, got {tables:?}"
        );
        assert_eq!(
            db.schema_version()
                .expect("the rolled-back database must be readable"),
            Some("1.4.0".to_string())
        );
        assert_eq!(
            count_rows(db.path(), "t"),
            2,
            "the pre-restore rows must be back"
        );
        assert!(
            !db.is_marked_unstartable(),
            "the rollback was proven, so the database must not be marked unstartable"
        );
        assert_eq!(err.code(), DbErrorCode::RestoreFailed);
        assert!(
            err.message().contains("rolled back"),
            "the failure must say the safety snapshot was re-applied: {}",
            err.message()
        );

        // A subsequent normal open must behave like the pre-restore database.
        drop(db);
        let reopened =
            Db::open(&DbConfig::new(&db_path)).expect("a rolled-back database must start");
        assert_eq!(
            reopened.schema_version().expect("version"),
            Some("1.4.0".to_string())
        );
        assert_eq!(count_rows(reopened.path(), "t"), 2);
    }

    #[test]
    fn a_restore_that_cannot_read_the_snapshot_leaves_the_live_database_alone() {
        let dir = TempDir::new();
        let (db, store) = fixture(dir.path());
        let db_path = db.path().to_path_buf();
        db.with(|connection| {
            connection
                .execute_batch(
                    "CREATE TABLE schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\
                     INSERT INTO schema_meta (key, value) VALUES ('schema_version', '1.4.0');\
                     CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT NOT NULL);\
                     INSERT INTO t (name) VALUES ('kept');",
                )
                .expect("seed the live database");
            Ok(())
        })
        .expect("seed");
        let record = store.create(&db).expect("snapshot");

        // A checksum-consistent snapshot that SQLite cannot read: `load` accepts
        // it, the copy fails, and the fail-closed path must still leave the
        // pre-restore database and no marker behind.
        std::fs::write(&record.snapshot_path, b"this is not a sqlite database").expect("corrupt");
        rewrite_recorded_snapshot_checksum(&record);

        let err = store
            .restore(&db, &record.id, Some("1.4.0"))
            .expect_err("an unreadable snapshot must not restore");
        assert_eq!(err.code(), DbErrorCode::RestoreFailed);

        assert_eq!(
            db.schema_version()
                .expect("the database must stay readable"),
            Some("1.4.0".to_string())
        );
        assert_eq!(count_rows(db.path(), "t"), 1);
        assert!(!db.is_marked_unstartable());

        drop(db);
        let reopened = Db::open(&DbConfig::new(&db_path)).expect("the database must still start");
        assert_eq!(
            reopened.schema_version().expect("version"),
            Some("1.4.0".to_string())
        );
    }
}
