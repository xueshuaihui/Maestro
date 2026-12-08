//! Connection policy.
//!
//! **One connection behind a mutex, no pool.** SQLite in WAL mode already allows
//! many readers and one writer, and the daemon is a single-instance process
//! (guaranteed by TASK-I1.1-003). Adding a pool would buy nothing and would cost
//! two real risks: extra writer contention, and two connections that can disagree
//! about which schema version they are looking at. The choice is recorded as
//! DB-I1.1-005-004 in the task execution plan.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;

use super::{DbError, DbErrorCode};

/// How long a writer waits for the lock before returning `SQLITE_BUSY`.
pub const DEFAULT_BUSY_TIMEOUT: Duration = Duration::from_millis(5_000);

/// Where the database lives and how patient it should be.
#[derive(Debug, Clone)]
pub struct DbConfig {
    path: PathBuf,
    busy_timeout: Duration,
}

impl DbConfig {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            busy_timeout: DEFAULT_BUSY_TIMEOUT,
        }
    }

    pub fn with_busy_timeout(mut self, busy_timeout: Duration) -> Self {
        self.busy_timeout = busy_timeout;
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A live handle to the Maestro database.
///
/// Cloning is cheap and shares the same connection, which is what the daemon
/// wants: every subsystem must see the same `PRAGMA` state and the same schema.
#[derive(Debug, Clone)]
pub struct Db {
    connection: Arc<Mutex<Connection>>,
    path: PathBuf,
}

impl Db {
    /// Open (or create) the database and put the connection into the state the
    /// rest of the system relies on.
    pub fn open(config: &DbConfig) -> Result<Self, DbError> {
        let path = config.path.clone();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    DbError::new(
                        DbErrorCode::OpenFailed,
                        format!(
                            "cannot create database directory {}: {error}",
                            parent.display()
                        ),
                    )
                })?;
            }
        }

        let connection = Connection::open(&path).map_err(|error| {
            DbError::sqlite(
                DbErrorCode::OpenFailed,
                &format!("cannot open database {}", path.display()),
                error,
            )
        })?;
        apply_pragmas(&connection, config)?;

        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            path,
        })
    }

    /// The database file behind this handle.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Run a closure with shared access to the connection.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T, DbError>) -> Result<T, DbError> {
        let guard = self.connection.lock().map_err(|_| {
            DbError::new(DbErrorCode::LockPoisoned, "connection mutex was poisoned")
        })?;
        f(&guard)
    }

    /// Run a closure with exclusive access — required to start a transaction or
    /// to be the destination of a backup.
    pub fn with_mut<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T, DbError>,
    ) -> Result<T, DbError> {
        let mut guard = self.connection.lock().map_err(|_| {
            DbError::new(DbErrorCode::LockPoisoned, "connection mutex was poisoned")
        })?;
        f(&mut guard)
    }

    /// `schema_meta.schema_version`, or `None` before any migration has run.
    pub fn schema_version(&self) -> Result<Option<String>, DbError> {
        self.with(|connection| {
            if !has_table(connection, "schema_meta")? {
                return Ok(None);
            }
            let mut statement = connection
                .prepare("SELECT value FROM schema_meta WHERE key = 'schema_version'")
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "read schema_version", error)
                })?;
            let mut rows = statement.query([]).map_err(|error| {
                DbError::sqlite(DbErrorCode::PostCheckFailed, "read schema_version", error)
            })?;
            match rows.next().map_err(|error| {
                DbError::sqlite(DbErrorCode::PostCheckFailed, "read schema_version", error)
            })? {
                Some(row) => {
                    let value: String = row.get(0).map_err(|error| {
                        DbError::sqlite(DbErrorCode::PostCheckFailed, "read schema_version", error)
                    })?;
                    Ok(Some(value))
                }
                None => Ok(None),
            }
        })
    }

    /// Whether the database already contains anything worth protecting.
    pub fn has_user_tables(&self) -> Result<bool, DbError> {
        self.with(|connection| {
            let count: i64 = connection
                .query_row(
                    "SELECT count(*) FROM sqlite_master \
                     WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                    [],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "count user tables", error)
                })?;
            Ok(count > 0)
        })
    }

    /// User table names, ordered — used by tests and by the failure path to prove
    /// that a rejected migration left nothing behind.
    pub fn table_names(&self) -> Result<Vec<String>, DbError> {
        self.with(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT name FROM sqlite_master \
                     WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "list tables", error)
                })?;
            let rows = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "list tables", error)
                })?;
            let mut names = Vec::new();
            for row in rows {
                names.push(row.map_err(|error| {
                    DbError::sqlite(DbErrorCode::PostCheckFailed, "list tables", error)
                })?);
            }
            Ok(names)
        })
    }

    /// Number of rows `PRAGMA foreign_key_check` reports. Zero means consistent.
    pub fn foreign_key_violations(&self) -> Result<usize, DbError> {
        self.with(|connection| {
            let mut statement =
                connection
                    .prepare("PRAGMA foreign_key_check")
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::PostCheckFailed,
                            "PRAGMA foreign_key_check",
                            error,
                        )
                    })?;
            let mut rows = statement.query([]).map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::PostCheckFailed,
                    "PRAGMA foreign_key_check",
                    error,
                )
            })?;
            let mut violations = 0usize;
            while rows
                .next()
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::PostCheckFailed,
                        "PRAGMA foreign_key_check",
                        error,
                    )
                })?
                .is_some()
            {
                violations += 1;
            }
            Ok(violations)
        })
    }

    /// Turn foreign key enforcement on or off for this connection.
    ///
    /// See [`set_foreign_keys_on`] for why this is not a bare `execute_batch`.
    pub fn set_foreign_keys(&self, enabled: bool) -> Result<(), DbError> {
        self.with(|connection| set_foreign_keys_on(connection, enabled))
    }

    /// Path of the marker that tells the next start "do not use this file".
    pub fn unstartable_marker(&self) -> PathBuf {
        let mut marker = self.path.clone();
        let name = marker
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "maestro.db".to_string());
        marker.set_file_name(format!("{name}.unstartable"));
        marker
    }

    /// Leave a fail-closed marker next to the database.
    pub(crate) fn mark_unstartable(&self, code: DbErrorCode, detail: &str) -> Result<(), DbError> {
        let marker = self.unstartable_marker();
        let body = format!(
            "code={}\ndetail={}\n",
            code.as_str(),
            detail.replace('\n', " ")
        );
        std::fs::write(&marker, body).map_err(|error| {
            DbError::new(
                DbErrorCode::Unstartable,
                format!(
                    "cannot write unstartable marker {}: {error}",
                    marker.display()
                ),
            )
        })
    }

    /// Remove the fail-closed marker after a verified recovery.
    pub(crate) fn clear_unstartable(&self) -> Result<(), DbError> {
        let marker = self.unstartable_marker();
        match std::fs::remove_file(&marker) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(DbError::new(
                DbErrorCode::Unstartable,
                format!(
                    "cannot clear unstartable marker {}: {error}",
                    marker.display()
                ),
            )),
        }
    }

    /// Whether a previous run left the database marked unstartable.
    pub fn is_marked_unstartable(&self) -> bool {
        self.unstartable_marker().exists()
    }
}

/// Whether `name` exists as a table.
pub(crate) fn has_table(connection: &Connection, name: &str) -> Result<bool, DbError> {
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
}

/// Switch foreign key enforcement on a connection and verify it took effect.
///
/// `PRAGMA foreign_keys` is silently ignored inside a transaction, so the caller
/// has to be in autocommit mode. That is checked rather than trusted: a silent
/// no-op here would quietly disable the integrity enforcement the migration path
/// and the daemon depend on.
pub(crate) fn set_foreign_keys_on(connection: &Connection, enabled: bool) -> Result<(), DbError> {
    if !connection.is_autocommit() {
        return Err(DbError::new(
            DbErrorCode::PragmaFailed,
            "PRAGMA foreign_keys cannot be changed inside a transaction",
        ));
    }
    let statement = if enabled {
        "PRAGMA foreign_keys = ON"
    } else {
        "PRAGMA foreign_keys = OFF"
    };
    connection
        .execute_batch(statement)
        .map_err(|error| DbError::sqlite(DbErrorCode::PragmaFailed, statement, error))?;
    let observed: i64 = connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .map_err(|error| {
            DbError::sqlite(DbErrorCode::PragmaFailed, "PRAGMA foreign_keys", error)
        })?;
    let expected = i64::from(enabled);
    if observed != expected {
        return Err(DbError::new(
            DbErrorCode::PragmaFailed,
            format!("foreign_keys is {observed}, expected {expected}"),
        ));
    }
    Ok(())
}

/// Put a fresh connection into the state the rest of the system relies on.
///
/// `journal_mode = WAL` is a non-transactional setting, so it is applied here —
/// outside any transaction, exactly as `migrations/README.md` requires — and its
/// return value is read back instead of assumed.
fn apply_pragmas(connection: &Connection, config: &DbConfig) -> Result<(), DbError> {
    connection
        .busy_timeout(config.busy_timeout)
        .map_err(|error| DbError::sqlite(DbErrorCode::PragmaFailed, "set busy_timeout", error))?;

    // Setter: returns no rows. Reading it with query_row would fail with
    // QueryReturnedNoRows, which is why it is executed and then read separately.
    connection
        .execute_batch("PRAGMA foreign_keys = ON")
        .map_err(|error| {
            DbError::sqlite(DbErrorCode::PragmaFailed, "PRAGMA foreign_keys = ON", error)
        })?;
    let foreign_keys: i64 = connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .map_err(|error| {
            DbError::sqlite(DbErrorCode::PragmaFailed, "PRAGMA foreign_keys", error)
        })?;
    if foreign_keys != 1 {
        return Err(DbError::new(
            DbErrorCode::PragmaFailed,
            "foreign key enforcement is not active on this connection",
        ));
    }

    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .map_err(|error| {
            DbError::sqlite(
                DbErrorCode::PragmaFailed,
                "PRAGMA journal_mode = WAL",
                error,
            )
        })?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(DbError::new(
            DbErrorCode::PragmaFailed,
            format!("journal_mode is {journal_mode}, expected wal"),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sqlite::test_support::TempDir;

    fn temp_db(dir: &Path) -> Db {
        Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("open")
    }

    #[test]
    fn open_creates_missing_directories() {
        let dir = TempDir::new();
        let nested = dir.path().join("a").join("b");
        let db = Db::open(&DbConfig::new(nested.join("maestro.db"))).expect("open");
        assert!(db.path().exists());
    }

    #[test]
    fn every_connection_gets_foreign_keys_and_wal() {
        let dir = TempDir::new();
        let db = temp_db(dir.path());
        let (foreign_keys, journal_mode) = db
            .with(|connection| {
                let foreign_keys: i64 = connection
                    .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                    .expect("pragma");
                let journal_mode: String = connection
                    .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                    .expect("pragma");
                Ok((foreign_keys, journal_mode))
            })
            .expect("query");
        assert_eq!(foreign_keys, 1);
        assert_eq!(journal_mode.to_lowercase(), "wal");
    }

    #[test]
    fn foreign_keys_are_enforced_not_just_declared() {
        let dir = TempDir::new();
        let db = temp_db(dir.path());
        db.with(|connection| {
            connection
                .execute_batch(
                    "CREATE TABLE parent (id TEXT PRIMARY KEY);
                     CREATE TABLE child (id TEXT PRIMARY KEY, parent_id TEXT REFERENCES parent(id));",
                )
                .expect("ddl");
            connection
                .execute("INSERT INTO parent (id) VALUES ('p1')", [])
                .expect("insert parent");
            connection
                .execute("INSERT INTO child (id, parent_id) VALUES ('c1', 'p1')", [])
                .expect("insert child");
            let orphan = connection.execute("INSERT INTO child (id, parent_id) VALUES ('c2', 'nope')", []);
            assert!(orphan.is_err(), "an orphan row must be rejected");
            Ok(())
        })
        .expect("work");
    }

    #[test]
    fn foreign_keys_cannot_be_switched_inside_a_transaction() {
        let dir = TempDir::new();
        let db = temp_db(dir.path());
        db.with_mut(|connection| {
            let transaction = connection.transaction().expect("begin");
            // Called on the connection directly (holding the handle lock while
            // asking the handle for a second lock would deadlock, which is a
            // test artefact, not a product behaviour).
            let err = set_foreign_keys_on(&transaction, false).expect_err("must refuse");
            assert_eq!(err.code(), DbErrorCode::PragmaFailed);
            transaction.rollback().expect("rollback");
            Ok(())
        })
        .expect("work");
        db.set_foreign_keys(false)
            .expect("works outside a transaction");
        db.set_foreign_keys(true).expect("restore");
    }

    #[test]
    fn schema_version_is_none_before_the_first_migration() {
        let dir = TempDir::new();
        let db = temp_db(dir.path());
        assert_eq!(db.schema_version().expect("read"), None);
        assert!(!db.has_user_tables().expect("tables"));
    }

    #[test]
    fn unstartable_marker_round_trips() {
        let dir = TempDir::new();
        let db = temp_db(dir.path());
        assert!(!db.is_marked_unstartable());
        db.mark_unstartable(DbErrorCode::MigrationFailed, "bad sql")
            .expect("mark");
        assert!(db.is_marked_unstartable());
        let body = std::fs::read_to_string(db.unstartable_marker()).expect("read marker");
        assert!(body.contains("DB_MIGRATION_FAILED"));
        db.clear_unstartable().expect("clear");
        assert!(!db.is_marked_unstartable());
        // Clearing twice is not an error: recovery must be idempotent.
        db.clear_unstartable().expect("clear again");
    }
}
