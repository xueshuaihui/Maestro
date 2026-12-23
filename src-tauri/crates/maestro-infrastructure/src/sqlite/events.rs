//! Events repository (TASK-I1.1-006, WP-02).
//!
//! Two statements carry the whole contract, both against the frozen table
//! `contracts/schema.sql:650-664` — **no schema change, no migration**:
//!
//! ```sql
//! INSERT INTO events (...) VALUES (...) ON CONFLICT(event_id) DO NOTHING;
//! SELECT cursor FROM events WHERE event_id = ?1;
//! SELECT ... FROM events WHERE cursor > ?1 ORDER BY cursor ASC LIMIT ?2;
//! ```
//!
//! Because `event_id` is `UNIQUE` and `cursor` is `INTEGER PRIMARY KEY
//! AUTOINCREMENT`, the first two statements give AC-02 (one row per fact, the
//! existing cursor is reported) and the third gives AC-01 (strictly increasing,
//! never-reused cursors) without an application-level lock.
//!
//! The event id's digest is computed **here** (this crate already pins `sha2`),
//! from the length-prefixed canonical preimage that
//! `maestro-application::events` defines and tests. The two halves are pinned
//! against the same fixed vectors, and the preimage is passed in rather than
//! re-derived, so there is exactly one definition of what gets hashed.

use rusqlite::{params, Connection, OptionalExtension};

use super::{sha256_hex, Db, DbError, DbErrorCode};

/// Prefix of a derived event id (mirrors `maestro_application::events::EVENT_ID_PREFIX`).
pub const EVENT_ID_PREFIX: &str = "evt-";

/// Implementation page cap (mirrors `maestro_application::events::cursor`).
pub const PAGE_LIMIT: u32 = 50;

/// One event to append.
///
/// `canonical_preimage` is the length-prefixed five-tuple built by the
/// application layer; everything else is a column value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvent {
    pub event_type: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub source: String,
    pub correlation_id: Option<String>,
    pub causation_id: Option<String>,
    pub payload_json: String,
    pub occurred_at: String,
    pub recorded_at: String,
    pub canonical_preimage: String,
}

impl NewEvent {
    /// The deterministic id this event will be stored under.
    pub fn event_id(&self) -> String {
        format!(
            "{EVENT_ID_PREFIX}{}",
            sha256_hex(self.canonical_preimage.as_bytes())
        )
    }
}

/// One stored event, exactly the columns the envelope is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEvent {
    pub cursor: i64,
    pub event_id: String,
    pub event_type: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub correlation_id: Option<String>,
    pub causation_id: Option<String>,
    pub source: String,
    pub payload_json: String,
    pub occurred_at: String,
    pub recorded_at: String,
}

/// Result of one append: the derived id, the cursor that belongs to it and
/// whether this call is the one that inserted the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppendRecord {
    pub event_id: String,
    pub cursor: i64,
    pub inserted: bool,
}

/// One bounded page of events plus the cursor to continue from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRowsPage {
    pub events: Vec<StoredEvent>,
    pub next_cursor: i64,
}

/// Read/write access to the `events` table.
pub struct EventRepository<'a> {
    db: &'a Db,
}

impl<'a> EventRepository<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Append one event. A duplicate `event_id` writes nothing and reports the
    /// cursor the existing row already has.
    pub fn append(&self, event: &NewEvent) -> Result<AppendRecord, DbError> {
        self.append_with_outbox(event, None)
    }

    /// Append one event and enqueue its outbox row **in the same transaction**,
    /// so an event never exists without the dispatch record that follows it.
    pub fn append_with_outbox(
        &self,
        event: &NewEvent,
        outbox: Option<&super::outbox::NewOutbox>,
    ) -> Result<AppendRecord, DbError> {
        let record = self.db.with_mut(|connection| {
            let transaction = connection.transaction().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "begin append transaction",
                    error,
                )
            })?;
            let record = append_in(&transaction, event, outbox)?;
            transaction.commit().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "commit append transaction",
                    error,
                )
            })?;
            Ok(record)
        })?;
        Ok(record)
    }

    /// One page: `cursor > after_cursor`, ascending, at most `min(limit, 50)` rows.
    pub fn page(&self, after_cursor: i64, limit: u32) -> Result<EventRowsPage, DbError> {
        if after_cursor < 0 {
            return Err(DbError::new(
                DbErrorCode::InvalidRequest,
                "after_cursor must be >= 0",
            ));
        }
        if limit == 0 {
            return Err(DbError::new(
                DbErrorCode::InvalidRequest,
                "limit must be >= 1",
            ));
        }
        let limit = limit.min(PAGE_LIMIT);
        self.db.with(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT cursor, event_id, event_type, aggregate_type, aggregate_id, \
                     correlation_id, causation_id, source, payload_json, occurred_at, recorded_at \
                     FROM events WHERE cursor > ?1 ORDER BY cursor ASC LIMIT ?2",
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "prepare event page", error)
                })?;
            let rows = statement
                .query_map(params![after_cursor, i64::from(limit)], read_event)
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "query event page", error)
                })?;
            let mut events = Vec::with_capacity(limit as usize);
            for row in rows {
                events.push(row.map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read event page", error)
                })?);
            }
            let next_cursor = match events.last() {
                Some(last) if last.cursor > after_cursor => last.cursor,
                _ => after_cursor,
            };
            Ok(EventRowsPage {
                events,
                next_cursor,
            })
        })
    }

    /// Highest cursor currently stored (`0` when the table is empty).
    pub fn max_cursor(&self) -> Result<i64, DbError> {
        self.db.with(|connection| {
            connection
                .query_row("SELECT COALESCE(MAX(cursor), 0) FROM events", [], |row| {
                    row.get(0)
                })
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read max cursor", error)
                })
        })
    }

    /// Row count, used by tests and by the diagnostics count of events.
    pub fn count(&self) -> Result<i64, DbError> {
        self.db.with(|connection| {
            connection
                .query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "count events", error)
                })
        })
    }

    /// The most recent event of one type, used to recover the last committed
    /// health state after a restart.
    pub fn latest_by_type(&self, event_type: &str) -> Result<Option<StoredEvent>, DbError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT cursor, event_id, event_type, aggregate_type, aggregate_id, \
                     correlation_id, causation_id, source, payload_json, occurred_at, recorded_at \
                     FROM events WHERE event_type = ?1 ORDER BY cursor DESC LIMIT 1",
                    params![event_type],
                    read_event,
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read latest event", error)
                })
        })
    }
}

fn read_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredEvent> {
    Ok(StoredEvent {
        cursor: row.get(0)?,
        event_id: row.get(1)?,
        event_type: row.get(2)?,
        aggregate_type: row.get(3)?,
        aggregate_id: row.get(4)?,
        correlation_id: row.get(5)?,
        causation_id: row.get(6)?,
        source: row.get(7)?,
        payload_json: row.get(8)?,
        occurred_at: row.get(9)?,
        recorded_at: row.get(10)?,
    })
}

/// Insert-if-absent plus read-back inside an open transaction.
///
/// `pub(crate)` because the outbox module appends the
/// `outbox.dispatch.unknown` fact in the same transaction as the terminal
/// transition.
pub(crate) fn append_in(
    connection: &Connection,
    event: &NewEvent,
    outbox: Option<&super::outbox::NewOutbox>,
) -> Result<AppendRecord, DbError> {
    if event.canonical_preimage.is_empty() {
        return Err(DbError::new(
            DbErrorCode::InvalidRequest,
            "canonical_preimage must not be empty",
        ));
    }
    let event_id = event.event_id();
    let inserted = connection
        .execute(
            "INSERT INTO events (event_id, event_type, aggregate_type, aggregate_id, \
             correlation_id, causation_id, source, payload_json, occurred_at, recorded_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
             ON CONFLICT(event_id) DO NOTHING",
            params![
                event_id,
                event.event_type,
                event.aggregate_type,
                event.aggregate_id,
                event.correlation_id,
                event.causation_id,
                event.source,
                event.payload_json,
                event.occurred_at,
                event.recorded_at,
            ],
        )
        .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert event", error))?
        > 0;
    let cursor: i64 = connection
        .query_row(
            "SELECT cursor FROM events WHERE event_id = ?1",
            params![event_id],
            |row| row.get(0),
        )
        .map_err(|error| {
            DbError::sqlite(
                DbErrorCode::EventReadFailed,
                "read back event cursor",
                error,
            )
        })?;
    if let Some(outbox) = outbox {
        super::outbox::enqueue_in(connection, outbox)?;
    }
    Ok(AppendRecord {
        event_id,
        cursor,
        inserted,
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

    /// A real database file with the published schema applied by the real runner.
    fn migrated(tag: &str) -> (TempDir, Db) {
        let dir = TempDir::new();
        let db = Db::open(&DbConfig::new(dir.path().join(format!("{tag}.db")))).expect("open");
        MigrationRunner::new(&db, repo_migrations())
            .migrate(Some("1.6.0"))
            .expect("migrate");
        // The TempDir must outlive the handle for the sidecar assertions below.
        (dir, db)
    }

    fn health_event(instance: &str, previous: &str, state: &str) -> NewEvent {
        NewEvent {
            event_type: "daemon.health.changed".to_string(),
            aggregate_type: "daemon".to_string(),
            aggregate_id: instance.to_string(),
            source: "maestro-daemon".to_string(),
            correlation_id: Some("cid-006-event-0001".to_string()),
            causation_id: Some("cause-event-0123456789abcdef".to_string()),
            payload_json: format!(r#"{{"previous_state":"{previous}","state":"{state}"}}"#),
            occurred_at: "2026-12-12T12:00:00.000Z".to_string(),
            recorded_at: "2026-12-12T12:00:00.000Z".to_string(),
            canonical_preimage: maestro_preimage(
                "daemon.health.changed",
                "daemon",
                instance,
                Some(previous),
                state,
            ),
        }
    }

    /// The canonical preimage layout, restated for this crate.
    ///
    /// `maestro-infrastructure` does not depend on `maestro-application` (the
    /// dependency edge would change `src-tauri/Cargo.lock`, which TASK-I1.1-006
    /// must not touch), so the production code takes the preimage as an input
    /// instead of rebuilding it. The test re-states the layout on purpose:
    /// `tc024_the_fixed_vector_matches_the_application_preimage` pins the byte
    /// string and the digest, so drift on *either* side of the split fails here.
    fn maestro_preimage(
        event_type: &str,
        aggregate_type: &str,
        aggregate_id: &str,
        previous_state: Option<&str>,
        state: &str,
    ) -> String {
        let fields = [
            event_type,
            aggregate_type,
            aggregate_id,
            previous_state.unwrap_or(""),
            state,
        ];
        fields
            .iter()
            .map(|field| format!("{}:{}", field.len(), field))
            .collect::<Vec<_>>()
            .join("")
    }

    #[test]
    fn tc024_the_fixed_vector_matches_the_application_preimage() {
        // Same bytes, same digest, same id as `maestro_application::events`
        // and as the pinned vector in `maestro-application/src/events/event.rs`.
        let event = health_event("inst-1", "RUNNING", "RUNNING");
        assert_eq!(
            event.canonical_preimage,
            "21:daemon.health.changed6:daemon6:inst-17:RUNNING7:RUNNING"
        );
        assert_eq!(
            event.event_id(),
            "evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168"
        );
    }

    #[test]
    fn tc024_append_then_duplicate_keeps_one_row_and_one_cursor() {
        let (_dir, db) = migrated("events-dup");
        let repository = EventRepository::new(&db);
        let event = health_event("inst-1", "RUNNING", "RUNNING");

        let first = repository.append(&event).expect("append");
        assert!(first.inserted);
        assert_eq!(first.cursor, 1);

        let second = repository.append(&event).expect("append duplicate");
        assert!(!second.inserted, "the second append must be a duplicate");
        assert_eq!(
            second.cursor, first.cursor,
            "the existing cursor is reported"
        );
        assert_eq!(second.event_id, first.event_id);
        assert_eq!(repository.count().expect("count"), 1);
        assert_eq!(repository.max_cursor().expect("max"), 1);
    }

    #[test]
    fn tc024_a_volatile_field_cannot_change_the_id() {
        let (_dir, db) = migrated("events-volatile");
        let repository = EventRepository::new(&db);
        let mut first = health_event("inst-1", "RUNNING", "RUNNING");
        let mut second = first.clone();
        second.correlation_id = Some("cid-006-other-0002".to_string());
        second.occurred_at = "2026-12-12T13:00:00.000Z".to_string();
        second.recorded_at = "2026-12-12T13:00:00.000Z".to_string();
        assert_eq!(repository.append(&first).expect("append").cursor, 1);
        let again = repository.append(&second).expect("append");
        assert!(!again.inserted);
        assert_eq!(repository.count().expect("count"), 1);

        // A real transition is a different fact and does get its own row.
        first.payload_json = r#"{"previous_state":"RUNNING","state":"STOPPED"}"#.to_string();
        first.canonical_preimage = maestro_preimage(
            "daemon.health.changed",
            "daemon",
            "inst-1",
            Some("RUNNING"),
            "STOPPED",
        );
        let stopped = repository.append(&first).expect("append transition");
        assert!(stopped.inserted);
        // A rejected `ON CONFLICT DO NOTHING` still consumes an AUTOINCREMENT
        // value, so cursors may have gaps — they are never reused and never go
        // backwards, which is the property AC-01 needs.
        assert!(stopped.cursor > again.cursor);
        assert_eq!(repository.count().expect("count"), 2);
    }

    #[test]
    fn tc041_paging_is_strictly_increasing_and_bounded() {
        let (_dir, db) = migrated("events-page");
        let repository = EventRepository::new(&db);
        for index in 0..60 {
            let event = health_event(&format!("inst-{index:03}"), "RUNNING", "RUNNING");
            repository.append(&event).expect("append");
        }

        let first = repository.page(0, 1_000).expect("page");
        assert_eq!(first.events.len(), PAGE_LIMIT as usize, "clamped to 50");
        assert_eq!(first.next_cursor, 50);
        let second = repository.page(first.next_cursor, 50).expect("page");
        assert_eq!(second.events.len(), 10);
        assert_eq!(second.next_cursor, 60);
        let third = repository.page(second.next_cursor, 50).expect("page");
        assert!(third.events.is_empty());
        assert_eq!(third.next_cursor, 60, "an empty page echoes after_cursor");

        let all: Vec<i64> = first
            .events
            .iter()
            .chain(second.events.iter())
            .map(|event| event.cursor)
            .collect();
        assert_eq!(all, (1..=60).collect::<Vec<_>>());
    }

    #[test]
    fn tc041_a_cursor_past_the_end_is_an_empty_page_not_an_error() {
        let (_dir, db) = migrated("events-tail");
        let repository = EventRepository::new(&db);
        repository
            .append(&health_event("inst-1", "RUNNING", "RUNNING"))
            .expect("append");
        let page = repository.page(999_999, 50).expect("page");
        assert!(page.events.is_empty());
        assert_eq!(page.next_cursor, 999_999);
    }

    #[test]
    fn tc041_a_malformed_page_request_is_rejected_before_any_read() {
        let (_dir, db) = migrated("events-malformed");
        let repository = EventRepository::new(&db);
        for (after, limit) in [(-1, 10), (0, 0)] {
            let error = repository.page(after, limit).expect_err("must reject");
            assert_eq!(error.code(), DbErrorCode::InvalidRequest);
        }
    }

    #[test]
    fn tc024_the_latest_event_of_a_type_is_readable_for_state_recovery() {
        let (_dir, db) = migrated("events-latest");
        let repository = EventRepository::new(&db);
        repository
            .append(&health_event("inst-1", "STOPPED", "RUNNING"))
            .expect("append");
        repository
            .append(&health_event("inst-1", "RUNNING", "STOPPED"))
            .expect("append");
        let latest = repository
            .latest_by_type("daemon.health.changed")
            .expect("read")
            .expect("row");
        assert_eq!(latest.cursor, 2);
        assert!(latest.payload_json.contains("STOPPED"));
        assert_eq!(
            repository
                .latest_by_type("outbox.dispatch.unknown")
                .expect("read"),
            None
        );
    }

    #[test]
    fn tc024_an_empty_preimage_is_refused_instead_of_hashed() {
        let (_dir, db) = migrated("events-empty");
        let repository = EventRepository::new(&db);
        let mut event = health_event("inst-1", "RUNNING", "RUNNING");
        event.canonical_preimage = String::new();
        let error = repository.append(&event).expect_err("must reject");
        assert_eq!(error.code(), DbErrorCode::InvalidRequest);
        assert_eq!(repository.count().expect("count"), 0);
    }
}
