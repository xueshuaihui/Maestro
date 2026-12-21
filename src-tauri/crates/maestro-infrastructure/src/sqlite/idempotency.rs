//! Command idempotency repository (TASK-I1.1-006, WP-02).
//!
//! The table is `contracts/schema.sql:715-723` (`command_idempotency`) and it is
//! used exactly as declared: one global `idempotency_key` primary key, the
//! request hash that key was first used with, the recorded response and a state
//! (`processing` / `completed` / `failed` / `unknown`).
//!
//! The repository is deliberately *mechanical*: it records what happened and
//! reports the three-way decision (`Execute` / `Replay` / `Conflict`). It does not
//! decide when a caller may write — `DbRuntime` in the desktop crate owns the
//! namespacing (`{method}|{target_scope}|{client_key}`) and the
//! "`unknown` after a crash" recovery, both of which are 016 behaviour that 006
//! must not change.
//!
//! `begin` is a single `INSERT ... ON CONFLICT DO NOTHING` followed by a read, so
//! two racing callers cannot both be told "execute".

use rusqlite::{params, OptionalExtension};

use super::{Db, DbError, DbErrorCode};

pub const STATE_COMPLETED: &str = "completed";
pub const STATE_FAILED: &str = "failed";

/// Stable conflict code, declared in `docs/10_IPC_API与事件契约.md`.
pub const CONFLICT_CODE: &str = "IDEMPOTENCY_CONFLICT";

/// One recorded idempotency row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandIdempotencyRow {
    pub idempotency_key: String,
    pub command_name: String,
    pub request_hash: String,
    pub response_json: Option<String>,
    pub state: String,
    pub created_at: String,
    pub updated_at: String,
}

/// What a caller must do with this key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeginOutcome {
    /// The key was free; a `processing` row is now recorded.
    Execute,
    /// The key is taken by a row with the same request hash.
    Replay(CommandIdempotencyRow),
    /// The key is taken by a *different* request body.
    Conflict(CommandIdempotencyRow),
}

/// Read/write access to `command_idempotency`.
pub struct CommandIdempotencyRepository<'a> {
    db: &'a Db,
}

impl<'a> CommandIdempotencyRepository<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Whether the table exists yet. Before the first migration it does not, and
    /// creating it early would defeat the fresh-database detection of
    /// TASK-I1.1-005.
    pub fn table_exists(&self) -> Result<bool, DbError> {
        self.db.with(|connection| {
            let count: i64 = connection
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' \
                     AND name = 'command_idempotency'",
                    [],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::IdempotencyFailed,
                        "inspect command_idempotency",
                        error,
                    )
                })?;
            Ok(count > 0)
        })
    }

    pub fn lookup(&self, key: &str) -> Result<Option<CommandIdempotencyRow>, DbError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT idempotency_key, command_name, request_hash, response_json, state, \
                     created_at, updated_at FROM command_idempotency WHERE idempotency_key = ?1",
                    params![key],
                    read_row,
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::IdempotencyFailed,
                        "read idempotency row",
                        error,
                    )
                })
        })
    }

    /// Reserve a key for one command execution, or report how the key was
    /// already used.
    pub fn begin(
        &self,
        key: &str,
        command_name: &str,
        request_hash: &str,
        now: &str,
    ) -> Result<BeginOutcome, DbError> {
        if key.trim().is_empty() {
            return Err(DbError::new(
                DbErrorCode::InvalidRequest,
                "idempotency_key must not be empty",
            ));
        }
        if request_hash.trim().is_empty() {
            return Err(DbError::new(
                DbErrorCode::InvalidRequest,
                "request_hash must not be empty",
            ));
        }
        self.db.with(|connection| {
            let reserved = connection
                .execute(
                    "INSERT INTO command_idempotency \
                     (idempotency_key, command_name, request_hash, response_json, state, created_at, updated_at) \
                     VALUES (?1, ?2, ?3, NULL, 'processing', ?4, ?4) \
                     ON CONFLICT(idempotency_key) DO NOTHING",
                    params![key, command_name, request_hash, now],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::IdempotencyFailed, "reserve idempotency key", error)
                })?
                > 0;
            if reserved {
                // This call is the one that took the key: exactly one caller can
                // be told "execute", whatever the clock says.
                return Ok(BeginOutcome::Execute);
            }
            let row = connection
                .query_row(
                    "SELECT idempotency_key, command_name, request_hash, response_json, state, \
                     created_at, updated_at FROM command_idempotency WHERE idempotency_key = ?1",
                    params![key],
                    read_row,
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::IdempotencyFailed, "read reserved row", error)
                })?;
            Ok(if row.request_hash == request_hash {
                BeginOutcome::Replay(row)
            } else {
                BeginOutcome::Conflict(row)
            })
        })
    }

    /// Record the final response of a successful execution.
    pub fn complete(&self, key: &str, response_json: &str, now: &str) -> Result<(), DbError> {
        self.update(key, STATE_COMPLETED, Some(response_json), now)
    }

    /// Record that the execution failed. A failure is not replayed as a result.
    pub fn fail(&self, key: &str, now: &str) -> Result<(), DbError> {
        self.update(key, STATE_FAILED, None, now)
    }

    fn update(
        &self,
        key: &str,
        state: &str,
        response_json: Option<&str>,
        now: &str,
    ) -> Result<(), DbError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "UPDATE command_idempotency SET state = ?2, \
                     response_json = COALESCE(?3, response_json), updated_at = ?4 \
                     WHERE idempotency_key = ?1",
                    params![key, state, response_json, now],
                )
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::IdempotencyFailed,
                        "update idempotency row",
                        error,
                    )
                })?;
            Ok(())
        })
    }
}

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CommandIdempotencyRow> {
    Ok(CommandIdempotencyRow {
        idempotency_key: row.get(0)?,
        command_name: row.get(1)?,
        request_hash: row.get(2)?,
        response_json: row.get(3)?,
        state: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_support::TempDir;
    use super::super::{DbConfig, MigrationRunner};
    use super::*;
    use std::path::{Path, PathBuf};

    fn repo_migrations() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("migrations")
    }

    fn migrated(tag: &str) -> (TempDir, Db) {
        let dir = TempDir::new();
        let db = Db::open(&DbConfig::new(dir.path().join(format!("{tag}.db")))).expect("open");
        MigrationRunner::new(&db, repo_migrations())
            .migrate(Some("1.5.0"))
            .expect("migrate");
        (dir, db)
    }

    #[test]
    fn tc041_a_free_key_executes_and_a_repeat_replays() {
        let (_dir, db) = migrated("idem-replay");
        let repository = CommandIdempotencyRepository::new(&db);
        assert!(repository.table_exists().expect("table"));
        let first = repository
            .begin(
                "db.migrate|scope|k1",
                "db.migrate",
                "hash-a",
                "2026-12-12T12:00:00.000Z",
            )
            .expect("begin");
        assert_eq!(first, BeginOutcome::Execute);
        repository
            .complete(
                "db.migrate|scope|k1",
                r#"{"state":"MIGRATED"}"#,
                "2026-12-12T12:00:01.000Z",
            )
            .expect("complete");
        let replay = repository
            .begin(
                "db.migrate|scope|k1",
                "db.migrate",
                "hash-a",
                "2026-12-12T12:00:02.000Z",
            )
            .expect("begin");
        match replay {
            BeginOutcome::Replay(row) => {
                assert_eq!(row.state, STATE_COMPLETED);
                assert_eq!(
                    row.response_json.as_deref(),
                    Some(r#"{"state":"MIGRATED"}"#)
                );
            }
            other => panic!("expected replay, got {other:?}"),
        }
    }

    #[test]
    fn tc041_the_same_key_with_a_different_body_conflicts() {
        let (_dir, db) = migrated("idem-conflict");
        let repository = CommandIdempotencyRepository::new(&db);
        repository
            .begin("k2", "db.backup", "hash-a", "2026-12-12T12:00:00.000Z")
            .expect("begin");
        repository
            .fail("k2", "2026-12-12T12:00:01.000Z")
            .expect("fail");
        match repository
            .begin("k2", "db.backup", "hash-b", "2026-12-12T12:00:02.000Z")
            .expect("begin")
        {
            BeginOutcome::Conflict(row) => {
                assert_eq!(row.request_hash, "hash-a");
                assert_eq!(row.state, STATE_FAILED);
            }
            other => panic!("expected conflict, got {other:?}"),
        }
        assert_eq!(CONFLICT_CODE, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn tc041_an_empty_key_or_hash_is_refused_before_any_write() {
        let (_dir, db) = migrated("idem-invalid");
        let repository = CommandIdempotencyRepository::new(&db);
        for (key, hash) in [("", "hash"), ("  ", "hash"), ("key", ""), ("key", "  ")] {
            let error = repository
                .begin(key, "db.migrate", hash, "2026-12-12T12:00:00.000Z")
                .expect_err("must reject");
            assert_eq!(error.code(), DbErrorCode::InvalidRequest);
        }
        assert_eq!(repository.lookup("key").expect("lookup"), None);
    }

    #[test]
    fn tc041_a_failed_row_is_not_replayed_as_a_result() {
        let (_dir, db) = migrated("idem-failed");
        let repository = CommandIdempotencyRepository::new(&db);
        repository
            .begin("k3", "db.restore", "hash-a", "2026-12-12T12:00:00.000Z")
            .expect("begin");
        repository
            .fail("k3", "2026-12-12T12:00:01.000Z")
            .expect("fail");
        let row = repository.lookup("k3").expect("lookup").expect("row");
        assert_eq!(row.state, STATE_FAILED);
        assert_eq!(row.response_json, None);
    }
}
