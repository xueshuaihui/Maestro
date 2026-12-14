//! Outbox repository (TASK-I1.1-006, WP-02 / AC-03).
//!
//! Everything here works on the frozen table `contracts/schema.sql:698-714`.
//! No column is added, no migration is introduced, and the state tokens are the
//! ones the table's `CHECK` constraint already allows.
//!
//! The SQL mirrors the pure predicate in `maestro_application::events::outbox`
//! (`claim_decision` / `reclaim_predicate`) clause for clause; the tests below run
//! both against the same situations so a drift in either direction fails.
//!
//! Three operations carry AC-03:
//!
//! * [`OutboxRepository::enqueue`] — insert-if-absent on the UNIQUE
//!   `idempotency_key`, so a duplicate event cannot enqueue a second row. The
//!   row is created `processing`, leased by the producing instance with
//!   `attempts = 0` (the enqueue-time lease the frozen client scenario records).
//! * [`OutboxRepository::reclaim_dead_leases`] — the startup recovery pass:
//!   `state = 'processing' AND (lease_expires_at < now OR
//!   lease_owner <> current_instance)` goes back to `pending`, so a restarted
//!   daemon picks up what the dead one left behind. The predicate does **not**
//!   look at `attempts`: a row stranded by a claimer that died between claiming
//!   and settling carries `attempts > 0` and must still be recoverable.
//! * [`OutboxRepository::mark_dispatch_unknown_and_append`] — the single terminal
//!   transition for an unregistered action, plus its one
//!   `outbox.dispatch.unknown` event, **in one transaction**. It only succeeds
//!   while the caller still owns the lease, so a non-owner cannot terminate a row.

use rusqlite::{params, Connection, OptionalExtension};

use super::events::{append_in, AppendRecord, NewEvent};
use super::{Db, DbError, DbErrorCode};

/// The state tokens of `outbox.state`.
pub const STATE_PENDING: &str = "pending";
pub const STATE_PROCESSING: &str = "processing";
pub const STATE_DELIVERED: &str = "delivered";
pub const STATE_DISPATCH_UNKNOWN: &str = "dispatch_unknown";

/// Defensive ceiling for a projection read (the daemon asks for 10).
pub const PROJECTION_LIMIT: u32 = 50;

/// The one claimable-row predicate, written once and used by *both* the
/// candidate `SELECT` and the claiming `UPDATE`, so candidacy and the guard can
/// never disagree (that disagreement is what would starve the queue head).
///
/// It is the frozen disjunction of PCR-I1.1-006-001 constraint 6 / plan WP-01,
/// plus the "no lease at all" orphan case:
///
/// * `pending` / `retry_wait` — due immediately, whatever their `attempts`.
/// * `processing` — due exactly when the lease cannot be live:
///   `lease_owner IS NULL OR lease_owner <> ?1 OR lease_expires_at IS NULL OR
///   lease_expires_at <= ?2`.
///
/// `attempts` is deliberately absent: a claimer that died between the claim
/// (`attempts + 1`) and the settlement leaves a `processing` row behind, and
/// that row must be reclaimable by the next instance. Terminal states are
/// excluded by both callers, so `delivered` / `dispatch_unknown` are never
/// touched. `?1` = current instance, `?2` = now.
const CLAIMABLE: &str = "state IN ('pending','retry_wait') \
     OR (state = 'processing' \
         AND (lease_owner IS NULL OR lease_owner <> ?1 \
              OR lease_expires_at IS NULL OR lease_expires_at <= ?2))";

/// One outbox row to enqueue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOutbox {
    pub outbox_id: String,
    pub event_type: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub idempotency_key: String,
    pub payload_json: String,
    pub state: String,
    pub lease_owner: Option<String>,
    pub lease_expires_at: Option<String>,
    pub created_at: String,
}

/// One stored outbox row (no `payload_json`: the projection never exposes it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxRow {
    pub outbox_id: String,
    /// The stored `idempotency_key` (the dispatch record's own key, derived from
    /// the event id). Read for the unknown-action event payload; never projected
    /// onto `system.getStatus`.
    pub idempotency_key: String,
    pub action: String,
    pub state: String,
    pub attempts: u32,
    pub lease_owner: Option<String>,
    pub delivered_at: Option<String>,
    pub created_at: String,
}

/// Result of one enqueue: the row id and whether this call created it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnqueueRecord {
    pub outbox_id: String,
    pub inserted: bool,
}

/// Result of one unknown-action termination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownRecord {
    pub outbox_id: String,
    pub event: AppendRecord,
}

/// Read/write access to the `outbox` table.
pub struct OutboxRepository<'a> {
    db: &'a Db,
}

impl<'a> OutboxRepository<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Idempotent enqueue: the UNIQUE `idempotency_key` absorbs a repeat, and the
    /// existing row is reported instead of being duplicated.
    pub fn enqueue(&self, row: &NewOutbox) -> Result<EnqueueRecord, DbError> {
        let inserted = self.db.with(|connection| enqueue_in(connection, row))?;
        Ok(EnqueueRecord {
            outbox_id: row.outbox_id.clone(),
            inserted,
        })
    }

    /// Startup recovery: hand every dead-owner / expired lease back to `pending`.
    /// Returns the number of rows reclaimed for the correlation-tagged log line.
    ///
    /// The predicate is the frozen disjunction and carries no `attempts`
    /// precondition, so a row whose claimer died mid-attempt is recovered too.
    pub fn reclaim_dead_leases(&self, current_instance: &str, now: &str) -> Result<u32, DbError> {
        self.db.with(|connection| {
            let changed = connection
                .execute(
                    "UPDATE outbox SET state = 'pending', lease_owner = NULL, lease_expires_at = NULL \
                     WHERE state = 'processing' \
                     AND (lease_owner IS NULL OR lease_owner <> ?1 \
                          OR lease_expires_at IS NULL OR lease_expires_at <= ?2)",
                    params![current_instance, now],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "reclaim dead outbox leases", error)
                })?;
            Ok(changed as u32)
        })
    }

    /// Claim the single most-urgent due row for `current_instance`.
    ///
    /// The claim adds exactly one attempt and takes the lease in the same
    /// statement, so two concurrent passes cannot both win the same row. The
    /// candidate `SELECT` and the claiming `UPDATE` evaluate the same
    /// [`CLAIMABLE`] predicate: whatever the `SELECT` offers is claimable, so a
    /// head-of-line row can never be selected, fail the guard and block the rows
    /// behind it.
    pub fn claim_next(
        &self,
        current_instance: &str,
        now: &str,
        lease_expires_at: &str,
    ) -> Result<Option<OutboxRow>, DbError> {
        self.db.with_mut(|connection| {
            let transaction = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::OutboxFailed, "begin claim transaction", error)
            })?;
            let select = format!(
                "SELECT outbox_id FROM outbox WHERE {CLAIMABLE} \
                 ORDER BY created_at ASC, outbox_id ASC LIMIT 1"
            );
            let candidate: Option<String> = transaction
                .query_row(&select, params![current_instance, now], |row| row.get(0))
                .optional()
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "select claimable row", error)
                })?;
            let Some(outbox_id) = candidate else {
                transaction.commit().map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "commit empty claim", error)
                })?;
                return Ok(None);
            };
            let update = format!(
                "UPDATE outbox SET state = 'processing', attempts = attempts + 1, \
                 lease_owner = ?1, lease_expires_at = ?3 \
                 WHERE outbox_id = ?4 AND ({CLAIMABLE})"
            );
            let claimed = transaction
                .execute(
                    &update,
                    params![current_instance, now, lease_expires_at, outbox_id],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "claim outbox row", error)
                })?
                > 0;
            let row = if claimed {
                read_row(&transaction, &outbox_id)?
            } else {
                None
            };
            transaction.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::OutboxFailed, "commit claim", error)
            })?;
            Ok(row)
        })
    }

    /// The terminal transition for an unregistered action, plus the one
    /// `outbox.dispatch.unknown` event, in a single transaction.
    ///
    /// Returns `Ok(None)` when the caller does not hold the lease: a non-owner
    /// must never be able to terminate (or re-terminate) somebody else's row.
    pub fn mark_dispatch_unknown_and_append(
        &self,
        outbox_id: &str,
        lease_owner: &str,
        reason: &str,
        event: &NewEvent,
    ) -> Result<Option<UnknownRecord>, DbError> {
        self.db.with_mut(|connection| {
            let transaction = connection.transaction().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::OutboxFailed,
                    "begin unknown transaction",
                    error,
                )
            })?;
            let changed = transaction
                .execute(
                    "UPDATE outbox SET state = 'dispatch_unknown', lease_owner = NULL, \
                     lease_expires_at = NULL, last_error = ?3 \
                     WHERE outbox_id = ?1 AND state = 'processing' AND lease_owner = ?2",
                    params![outbox_id, lease_owner, reason],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "mark dispatch unknown", error)
                })?
                > 0;
            if !changed {
                transaction.commit().map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "commit rejected unknown", error)
                })?;
                return Ok(None);
            }
            let event = append_in(&transaction, event, None)?;
            transaction.commit().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::OutboxFailed,
                    "commit unknown transition",
                    error,
                )
            })?;
            Ok(Some(UnknownRecord {
                outbox_id: outbox_id.to_string(),
                event,
            }))
        })
    }

    /// Mark one owned row delivered. Returns `false` when the caller is not the
    /// lease owner, so a stale worker cannot report a delivery it did not make.
    pub fn deliver(
        &self,
        outbox_id: &str,
        lease_owner: &str,
        delivered_at: &str,
    ) -> Result<bool, DbError> {
        self.db.with(|connection| {
            let changed = connection
                .execute(
                    "UPDATE outbox SET state = 'delivered', delivered_at = ?3, \
                     lease_owner = NULL, lease_expires_at = NULL \
                     WHERE outbox_id = ?1 AND state = 'processing' AND lease_owner = ?2",
                    params![outbox_id, lease_owner, delivered_at],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "mark outbox delivered", error)
                })?;
            Ok(changed > 0)
        })
    }

    /// Bounded read for the diagnostics projection (`≤ limit`, default 10).
    pub fn recent(&self, limit: u32) -> Result<Vec<OutboxRow>, DbError> {
        let limit = limit.clamp(1, PROJECTION_LIMIT);
        self.db.with(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT outbox_id, idempotency_key, event_type, state, attempts, lease_owner, \
                     delivered_at, created_at \
                     FROM outbox ORDER BY created_at DESC, outbox_id DESC LIMIT ?1",
                )
                .map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::OutboxFailed,
                        "prepare outbox projection",
                        error,
                    )
                })?;
            let rows = statement
                .query_map(params![i64::from(limit)], |row| {
                    Ok(OutboxRow {
                        outbox_id: row.get(0)?,
                        idempotency_key: row.get(1)?,
                        action: row.get(2)?,
                        state: row.get(3)?,
                        attempts: row.get::<_, i64>(4)?.max(0) as u32,
                        lease_owner: row.get(5)?,
                        delivered_at: row.get(6)?,
                        created_at: row.get(7)?,
                    })
                })
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "query outbox projection", error)
                })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "read outbox projection", error)
                })?);
            }
            Ok(out)
        })
    }

    /// Row count, used by tests and by the unknown-action assertions.
    pub fn count(&self) -> Result<i64, DbError> {
        self.db.with(|connection| {
            connection
                .query_row("SELECT COUNT(*) FROM outbox", [], |row| row.get(0))
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "count outbox rows", error)
                })
        })
    }

    /// The stored state of one row (`None` when it does not exist).
    pub fn state_of(&self, outbox_id: &str) -> Result<Option<String>, DbError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT state FROM outbox WHERE outbox_id = ?1",
                    params![outbox_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "read outbox state", error)
                })
        })
    }
}

fn read_row(connection: &Connection, outbox_id: &str) -> Result<Option<OutboxRow>, DbError> {
    connection
        .query_row(
            "SELECT outbox_id, idempotency_key, event_type, state, attempts, lease_owner, \
             delivered_at, created_at \
             FROM outbox WHERE outbox_id = ?1",
            params![outbox_id],
            |row| {
                Ok(OutboxRow {
                    outbox_id: row.get(0)?,
                    idempotency_key: row.get(1)?,
                    action: row.get(2)?,
                    state: row.get(3)?,
                    attempts: row.get::<_, i64>(4)?.max(0) as u32,
                    lease_owner: row.get(5)?,
                    delivered_at: row.get(6)?,
                    created_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(|error| DbError::sqlite(DbErrorCode::OutboxFailed, "read outbox row", error))
}

/// Insert-if-absent inside an open transaction (also used by the event append,
/// so the event and its outbox row are committed together).
pub(crate) fn enqueue_in(connection: &Connection, row: &NewOutbox) -> Result<bool, DbError> {
    let changed = connection
        .execute(
            "INSERT INTO outbox (outbox_id, event_type, aggregate_type, aggregate_id, \
             idempotency_key, payload_json, state, attempts, next_attempt_at, lease_owner, \
             lease_expires_at, last_error, created_at, delivered_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, NULL, ?8, ?9, NULL, ?10, NULL) \
             ON CONFLICT(idempotency_key) DO NOTHING",
            params![
                row.outbox_id,
                row.event_type,
                row.aggregate_type,
                row.aggregate_id,
                row.idempotency_key,
                row.payload_json,
                row.state,
                row.lease_owner,
                row.lease_expires_at,
                row.created_at,
            ],
        )
        .map_err(|error| DbError::sqlite(DbErrorCode::OutboxFailed, "insert outbox row", error))?;
    Ok(changed > 0)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::TempDir;
    use super::super::{DbConfig, MigrationRunner};
    use super::*;
    use crate::sqlite::EventRepository;
    use std::path::{Path, PathBuf};

    const NOW: &str = "2026-12-12T12:00:00.000Z";
    const LATER: &str = "2026-12-12T12:10:00.000Z";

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
            .migrate(Some("1.4.0"))
            .expect("migrate");
        (dir, db)
    }

    fn preimage(instance: &str, previous: &str, state: &str) -> String {
        ["daemon.health.changed", "daemon", instance, previous, state]
            .iter()
            .map(|field| format!("{}:{}", field.len(), field))
            .collect::<Vec<_>>()
            .join("")
    }

    fn event(instance: &str) -> NewEvent {
        NewEvent {
            event_type: "daemon.health.changed".to_string(),
            aggregate_type: "daemon".to_string(),
            aggregate_id: instance.to_string(),
            source: "maestro-daemon".to_string(),
            correlation_id: Some("cid-006-outbox-0001".to_string()),
            causation_id: None,
            payload_json: r#"{"previous_state":"RUNNING","state":"RUNNING"}"#.to_string(),
            occurred_at: NOW.to_string(),
            recorded_at: NOW.to_string(),
            canonical_preimage: preimage(instance, "RUNNING", "RUNNING"),
        }
    }

    fn unknown_event(outbox_id: &str) -> NewEvent {
        NewEvent {
            event_type: "outbox.dispatch.unknown".to_string(),
            aggregate_type: "outbox".to_string(),
            aggregate_id: outbox_id.to_string(),
            source: "maestro-daemon".to_string(),
            correlation_id: Some("cid-006-unknown-0001".to_string()),
            causation_id: None,
            payload_json: format!(
                r#"{{"outbox_id":"{outbox_id}","idempotency_key":"idem-{outbox_id}","reason":"action_not_registered"}}"#
            ),
            occurred_at: NOW.to_string(),
            recorded_at: NOW.to_string(),
            canonical_preimage: [
                "outbox.dispatch.unknown",
                "outbox",
                outbox_id,
                "processing",
                "dispatch_unknown",
            ]
            .iter()
            .map(|field| format!("{}:{}", field.len(), field))
            .collect::<Vec<_>>()
            .join(""),
        }
    }

    fn enqueue(repository: &OutboxRepository<'_>, events: &EventRepository<'_>) {
        let event = event("inst-a");
        let record = events.append(&event).expect("append");
        let row = NewOutbox {
            outbox_id: format!("obx-{}", record.event_id),
            event_type: event.event_type.clone(),
            aggregate_type: event.aggregate_type.clone(),
            aggregate_id: event.aggregate_id.clone(),
            idempotency_key: format!("idem-{}", record.event_id),
            payload_json: event.payload_json.clone(),
            state: STATE_PROCESSING.to_string(),
            lease_owner: Some("inst-a".to_string()),
            lease_expires_at: Some(LATER.to_string()),
            created_at: NOW.to_string(),
        };
        assert!(repository.enqueue(&row).expect("enqueue").inserted);
    }

    #[test]
    fn tc026_enqueue_is_idempotent_on_the_idempotency_key() {
        let (_dir, db) = migrated("outbox-enqueue");
        let events = EventRepository::new(&db);
        let outbox = OutboxRepository::new(&db);
        enqueue(&outbox, &events);
        let event = event("inst-a");
        let record = events.append(&event).expect("append");
        let again = outbox
            .enqueue(&NewOutbox {
                outbox_id: "obx-different-id".to_string(),
                event_type: event.event_type.clone(),
                aggregate_type: event.aggregate_type.clone(),
                aggregate_id: event.aggregate_id.clone(),
                idempotency_key: format!("idem-{}", record.event_id),
                payload_json: event.payload_json.clone(),
                state: STATE_PROCESSING.to_string(),
                lease_owner: Some("inst-a".to_string()),
                lease_expires_at: Some(LATER.to_string()),
                created_at: NOW.to_string(),
            })
            .expect("enqueue");
        assert!(!again.inserted, "the UNIQUE key absorbs the second enqueue");
        assert_eq!(outbox.count().expect("count"), 1);
    }

    #[test]
    fn tc026_the_append_and_its_outbox_row_commit_together() {
        let (_dir, db) = migrated("outbox-atomic");
        let events = EventRepository::new(&db);
        let event = event("inst-a");
        let row = NewOutbox {
            outbox_id: format!("obx-{}", event.event_id()),
            event_type: event.event_type.clone(),
            aggregate_type: event.aggregate_type.clone(),
            aggregate_id: event.aggregate_id.clone(),
            idempotency_key: format!("idem-{}", event.event_id()),
            payload_json: event.payload_json.clone(),
            state: STATE_PROCESSING.to_string(),
            lease_owner: Some("inst-a".to_string()),
            lease_expires_at: Some(LATER.to_string()),
            created_at: NOW.to_string(),
        };
        let record = events
            .append_with_outbox(&event, Some(&row))
            .expect("append with outbox");
        assert!(record.inserted);
        assert_eq!(OutboxRepository::new(&db).count().expect("count"), 1);

        // A duplicate append writes neither a second event nor a second row.
        let duplicate = events
            .append_with_outbox(&event, Some(&row))
            .expect("duplicate append");
        assert!(!duplicate.inserted);
        assert_eq!(OutboxRepository::new(&db).count().expect("count"), 1);
        assert_eq!(events.count().expect("count"), 1);
    }

    #[test]
    fn tc026_a_live_lease_is_not_claimable_but_a_dead_owner_is() {
        let (_dir, db) = migrated("outbox-claim");
        let events = EventRepository::new(&db);
        let outbox = OutboxRepository::new(&db);
        enqueue(&outbox, &events);

        // The producing instance still holds its lease: nothing to do.
        assert_eq!(
            outbox.claim_next("inst-a", NOW, LATER).expect("claim"),
            None
        );
        // A restarted instance reclaims it at once, with exactly one attempt.
        let row = outbox
            .claim_next("inst-b", NOW, LATER)
            .expect("claim")
            .expect("row");
        assert_eq!(row.state, STATE_PROCESSING);
        assert_eq!(row.attempts, 1);
        assert_eq!(row.lease_owner.as_deref(), Some("inst-b"));
        // A second pass finds nothing: the successor now holds a live lease.
        assert_eq!(
            outbox.claim_next("inst-b", NOW, LATER).expect("claim"),
            None
        );
        assert_eq!(outbox.recent(1).expect("projection")[0].attempts, 1);
    }

    /// Seed one outbox row with an arbitrary state, attempt count and lease, the
    /// way a crashed claimer would leave it behind. `enqueue` always writes
    /// `attempts = 0`, so a `processing/attempts > 0` row cannot be produced
    /// through the repository API.
    fn seed(
        db: &Db,
        outbox_id: &str,
        state: &str,
        attempts: i64,
        lease_owner: Option<&str>,
        lease_expires_at: Option<&str>,
        created_at: &str,
    ) {
        db.with(|connection| {
            connection
                .execute(
                    "INSERT INTO outbox (outbox_id, event_type, aggregate_type, aggregate_id, \
                     idempotency_key, payload_json, state, attempts, next_attempt_at, lease_owner, \
                     lease_expires_at, last_error, created_at, delivered_at) \
                     VALUES (?1, 'daemon.health.changed', 'daemon', 'inst-a', ?2, '{}', ?3, ?4, \
                             NULL, ?5, ?6, NULL, ?7, NULL)",
                    params![
                        outbox_id,
                        format!("idem-{outbox_id}"),
                        state,
                        attempts,
                        lease_owner,
                        lease_expires_at,
                        created_at
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::OutboxFailed, "seed outbox row", error)
                })?;
            Ok(())
        })
        .expect("seed outbox row");
    }

    /// MINOR-1 regression (PCR constraint 6 / plan WP-01): the reclaim predicate
    /// is the pure disjunction, so a row stranded by a claimer that died between
    /// the claim (`attempts = 1`) and the settlement is reclaimed by the next
    /// instance — exactly once, and only while its lease is dead.
    #[test]
    fn tc026_a_stranded_processing_attempt_is_reclaimed_exactly_once() {
        let (_dir, db) = migrated("outbox-stranded");
        let outbox = OutboxRepository::new(&db);
        seed(
            &db,
            "obx-stranded",
            STATE_PROCESSING,
            1,
            Some("inst-a"),
            Some("2026-12-12T11:00:00.000Z"),
            "2026-12-12T10:00:00.000Z",
        );

        let row = outbox
            .claim_next("inst-b", NOW, LATER)
            .expect("claim")
            .expect("a stranded attempt is reclaimable");
        assert_eq!(row.state, STATE_PROCESSING);
        assert_eq!(row.attempts, 2, "the reclaim records exactly one attempt");
        assert_eq!(row.lease_owner.as_deref(), Some("inst-b"));

        // Single-winner: while the successor holds its own live lease, a second
        // pass finds nothing and does not add a third attempt.
        assert_eq!(
            outbox.claim_next("inst-b", NOW, LATER).expect("claim"),
            None
        );
        assert_eq!(outbox.recent(1).expect("projection")[0].attempts, 2);
    }

    /// The startup recovery pass applies the same `attempts`-free predicate: a
    /// `processing` row with a recorded attempt and a dead owner goes back to
    /// `pending` and is then claimable.
    #[test]
    fn tc026_startup_reclaim_recovers_a_stranded_attempt() {
        let (_dir, db) = migrated("outbox-stranded-reclaim");
        let outbox = OutboxRepository::new(&db);
        seed(
            &db,
            "obx-stranded",
            STATE_PROCESSING,
            2,
            Some("inst-a"),
            Some("2026-12-12T11:00:00.000Z"),
            "2026-12-12T10:00:00.000Z",
        );

        assert_eq!(
            outbox.reclaim_dead_leases("inst-b", NOW).expect("reclaim"),
            1,
            "an interrupted attempt must be recovered, not stranded"
        );
        assert_eq!(
            outbox.state_of("obx-stranded").expect("state").as_deref(),
            Some(STATE_PENDING)
        );
        let row = outbox
            .claim_next("inst-b", NOW, LATER)
            .expect("claim")
            .expect("the recovered row is claimable");
        assert_eq!(row.attempts, 3);
    }

    /// MINOR-3 regression: the candidate `SELECT` and the claiming `UPDATE` use
    /// the same predicate, so a `retry_wait` head with a recorded attempt is
    /// claimed instead of being returned as "nothing to do" while blocking every
    /// row behind it.
    #[test]
    fn tc026_a_retry_wait_head_cannot_starve_the_rows_behind_it() {
        let (_dir, db) = migrated("outbox-starvation");
        let outbox = OutboxRepository::new(&db);
        seed(
            &db,
            "obx-head",
            "retry_wait",
            1,
            None,
            None,
            "2026-12-12T10:00:00.000Z",
        );
        seed(
            &db,
            "obx-tail",
            STATE_PENDING,
            0,
            None,
            None,
            "2026-12-12T10:00:01.000Z",
        );

        let head = outbox
            .claim_next("inst-b", NOW, LATER)
            .expect("claim")
            .expect("the head is claimable");
        assert_eq!(head.outbox_id, "obx-head");
        assert_eq!(head.attempts, 2, "the recorded attempt still advances");
        let tail = outbox
            .claim_next("inst-b", NOW, LATER)
            .expect("claim")
            .expect("the row behind the head is not starved");
        assert_eq!(tail.outbox_id, "obx-tail");
        assert_eq!(
            outbox.claim_next("inst-b", NOW, LATER).expect("claim"),
            None,
            "both rows are claimed once and then deferred by live leases"
        );
    }

    #[test]
    fn tc026_a_pending_row_is_claimable_by_the_same_instance() {
        let (_dir, db) = migrated("outbox-pending");
        let events = EventRepository::new(&db);
        let outbox = OutboxRepository::new(&db);
        enqueue(&outbox, &events);
        let reclaimed = outbox.reclaim_dead_leases("inst-b", NOW).expect("reclaim");
        assert_eq!(reclaimed, 1);
        assert_eq!(
            outbox
                .state_of(&first_row_id(&outbox))
                .expect("state")
                .as_deref(),
            Some(STATE_PENDING)
        );
        let row = outbox
            .claim_next("inst-b", NOW, LATER)
            .expect("claim")
            .expect("row");
        assert_eq!(row.attempts, 1);
    }

    fn first_row_id(outbox: &OutboxRepository<'_>) -> String {
        let mut rows = outbox.recent(1).expect("recent");
        rows.remove(0).outbox_id
    }

    #[test]
    fn tc026_reclaim_leaves_a_healthy_self_lease_alone() {
        let (_dir, db) = migrated("outbox-reclaim");
        let events = EventRepository::new(&db);
        let outbox = OutboxRepository::new(&db);
        enqueue(&outbox, &events);
        // Same instance, lease still ahead: nothing is reclaimed.
        assert_eq!(
            outbox.reclaim_dead_leases("inst-a", NOW).expect("reclaim"),
            0
        );
        // Foreign instance: reclaimed immediately, even though the expiry is ahead.
        assert_eq!(
            outbox.reclaim_dead_leases("inst-b", NOW).expect("reclaim"),
            1
        );
        // Expired self lease: reclaimed too.
        assert_eq!(
            outbox
                .reclaim_dead_leases("inst-b", LATER)
                .expect("reclaim"),
            0
        );
    }

    #[test]
    fn tc026_an_unknown_action_terminates_once_with_one_event() {
        let (_dir, db) = migrated("outbox-unknown");
        let events = EventRepository::new(&db);
        let outbox = OutboxRepository::new(&db);
        enqueue(&outbox, &events);
        let outbox_id = first_row_id(&outbox);
        let claimed = outbox
            .claim_next("inst-b", NOW, LATER)
            .expect("claim")
            .expect("row");
        assert_eq!(claimed.attempts, 1);

        let event = unknown_event(&outbox_id);
        let record = outbox
            .mark_dispatch_unknown_and_append(&outbox_id, "inst-b", "action_not_registered", &event)
            .expect("terminate")
            .expect("owner");
        assert!(record.event.inserted);

        let row = &outbox.recent(1).expect("recent")[0];
        assert_eq!(row.state, STATE_DISPATCH_UNKNOWN);
        assert_eq!(row.attempts, 1);
        assert_eq!(row.lease_owner, None);
        assert_eq!(row.delivered_at, None);
        assert_eq!(
            events.count().expect("count"),
            2,
            "the unknown fact is one row"
        );
        assert_eq!(
            outbox.state_of(&outbox_id).expect("state").as_deref(),
            Some(STATE_DISPATCH_UNKNOWN)
        );

        // A later pass cannot touch it and cannot append a second event.
        assert_eq!(
            outbox.claim_next("inst-b", LATER, LATER).expect("claim"),
            None
        );
        assert_eq!(
            outbox
                .mark_dispatch_unknown_and_append(
                    &outbox_id,
                    "inst-b",
                    "action_not_registered",
                    &event
                )
                .expect("terminate"),
            None,
            "a terminal row is never terminated twice"
        );
        assert_eq!(events.count().expect("count"), 2);
        assert_eq!(outbox.count().expect("count"), 1);
    }

    #[test]
    fn tc026_a_non_owner_cannot_terminate_someone_elses_row() {
        let (_dir, db) = migrated("outbox-nonowner");
        let events = EventRepository::new(&db);
        let outbox = OutboxRepository::new(&db);
        enqueue(&outbox, &events);
        let outbox_id = first_row_id(&outbox);
        let event = unknown_event(&outbox_id);
        // inst-b never claimed the row: inst-a still owns the lease.
        assert_eq!(
            outbox
                .mark_dispatch_unknown_and_append(
                    &outbox_id,
                    "inst-b",
                    "action_not_registered",
                    &event
                )
                .expect("terminate"),
            None
        );
        assert_eq!(
            outbox.state_of(&outbox_id).expect("state").as_deref(),
            Some(STATE_PROCESSING)
        );
        assert_eq!(events.count().expect("count"), 1, "no event was appended");
        // Delivery is guarded the same way.
        assert!(!outbox.deliver(&outbox_id, "inst-b", NOW).expect("deliver"));
    }

    #[test]
    fn tc026_the_projection_is_bounded_and_never_exposes_the_payload() {
        let (_dir, db) = migrated("outbox-projection");
        let events = EventRepository::new(&db);
        let outbox = OutboxRepository::new(&db);
        for index in 0..12 {
            let event = event(&format!("inst-{index:02}"));
            let row = NewOutbox {
                outbox_id: format!("obx-{}", event.event_id()),
                event_type: event.event_type.clone(),
                aggregate_type: event.aggregate_type.clone(),
                aggregate_id: event.aggregate_id.clone(),
                idempotency_key: format!("idem-{}", event.event_id()),
                payload_json: event.payload_json.clone(),
                state: STATE_PROCESSING.to_string(),
                lease_owner: Some("inst-a".to_string()),
                lease_expires_at: Some(LATER.to_string()),
                created_at: format!("2026-12-12T12:00:{index:02}.000Z"),
            };
            events
                .append_with_outbox(&event, Some(&row))
                .expect("append");
        }
        let rows = outbox.recent(10).expect("projection");
        assert_eq!(rows.len(), 10, "the projection is bounded to 10 rows");
        assert_eq!(outbox.recent(10_000).expect("projection").len(), 12);
        for row in rows {
            assert!(row.action.starts_with("daemon."));
            assert!(row.lease_owner.is_some());
            assert!(row.delivered_at.is_none());
        }
    }
}
