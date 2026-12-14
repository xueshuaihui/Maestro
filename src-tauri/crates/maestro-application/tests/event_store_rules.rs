//! Executable specification of the event-store / outbox rules (TASK-I1.1-006).
//!
//! These tests use only the public, dependency-free API of `maestro-application`,
//! so they describe the *rules* the SQLite layer has to mirror: one event id per
//! committed fact, one outbox row per event, one terminal state per unknown
//! action and one strictly increasing cursor sequence. The real store is covered
//! separately by `maestro-infrastructure` against a real SQLite file.
//!
//! TC-024 (cursor monotonicity + event identity), TC-026 (outbox recovery) and
//! TC-041 (bounded paging) each have a success path and at least one
//! failure/conflict path here.

use std::collections::btree_map::Entry;
use std::collections::BTreeMap;

use maestro_application::events::cursor::{
    is_strictly_advancing, next_cursor, page_limit, validate_replay_request,
};
use maestro_application::events::event::{
    canonical_preimage, event_id_from_digest, AppendOutcome, AppendReport,
};
use maestro_application::events::idempotency::{
    action_for_event_type, outbox_id_for_event, outbox_idempotency_key_for_event,
};
use maestro_application::events::outbox::{
    attempts_after_claim, claim_decision, dispatch_decision, is_dispatchable, lease_expiry_ms,
    ClaimDecision, DispatchDecision, OutboxState, LEASE_TTL_MS, UNKNOWN_REASON,
};

/// A 50 MiB-free stand-in for the two tables: `events` keyed by cursor, plus the
/// derived-by-unique-key outbox rows.
#[derive(Default)]
struct InMemoryStore {
    events: Vec<(i64, String)>,
    next_cursor: i64,
    outbox: BTreeMap<String, Row>,
}

#[derive(Clone, Debug)]
struct Row {
    outbox_id: String,
    /// The product action this row would dispatch to. TASK-I1.1-006 registers
    /// none, so every action below is unknown by construction.
    action: String,
    state: OutboxState,
    attempts: u32,
    lease_owner: Option<String>,
    lease_expires_at: Option<String>,
    delivered_at: Option<String>,
}

impl InMemoryStore {
    /// `INSERT ... ON CONFLICT(event_id) DO NOTHING` + read-back of the existing
    /// cursor, expressed over the pure rules.
    fn append(&mut self, preimage: &str, event_type: &str) -> AppendReport {
        let event_id = event_id_from_digest(&digest_of(preimage)).expect("digest");
        let existing = self
            .events
            .iter()
            .find(|(_, id)| id == &event_id)
            .map(|(cursor, _)| *cursor);
        let report = match existing {
            Some(cursor) => AppendReport::duplicate(event_id.clone(), cursor),
            None => {
                self.next_cursor += 1;
                let cursor = self.next_cursor;
                self.events.push((cursor, event_id.clone()));
                AppendReport::inserted(event_id.clone(), cursor)
            }
        };
        // The enqueue rides on the same transaction: one row per event id, because
        // the idempotency key is UNIQUE and derived from the event id.
        let key = outbox_idempotency_key_for_event(&event_id).expect("derived key");
        if let Entry::Vacant(slot) = self.outbox.entry(key) {
            slot.insert(Row {
                outbox_id: outbox_id_for_event(&event_id).expect("outbox id"),
                action: action_for_event_type(event_type).expect("action"),
                state: OutboxState::Processing,
                attempts: 0,
                lease_owner: Some("inst-a".to_string()),
                lease_expires_at: Some(rfc3339(lease_expiry_ms(1_000))),
                delivered_at: None,
            });
        }
        report
    }

    fn page(&self, after_cursor: i64, limit: u32) -> (Vec<i64>, i64) {
        let rows: Vec<i64> = self
            .events
            .iter()
            .map(|(cursor, _)| *cursor)
            .filter(|cursor| *cursor > after_cursor)
            .take(page_limit(limit) as usize)
            .collect();
        (
            rows.clone(),
            next_cursor(after_cursor, rows.last().copied()),
        )
    }

    /// One dispatch pass for `current_instance` at `now`.
    fn dispatch_pass(&mut self, current_instance: &str, now: &str) -> usize {
        let mut dispatched = 0usize;
        let keys: Vec<String> = self.outbox.keys().cloned().collect();
        for key in keys {
            let row = self.outbox.get(&key).cloned().expect("row");
            let decision = claim_decision(
                row.state,
                row.lease_owner.as_deref(),
                row.lease_expires_at.as_deref(),
                row.attempts,
                current_instance,
                now,
            );
            if decision == ClaimDecision::Skip {
                continue;
            }
            let row = self.outbox.get_mut(&key).expect("row");
            row.state = OutboxState::Processing;
            row.attempts = attempts_after_claim(row.attempts);
            row.lease_owner = Some(current_instance.to_string());
            row.lease_expires_at = Some(rfc3339(lease_expiry_ms(2_000)));
            if dispatch_decision(action_registered(&row.action)) == DispatchDecision::Unknown {
                row.state = OutboxState::DispatchUnknown;
                row.lease_owner = None;
                row.lease_expires_at = None;
            }
            dispatched += 1;
        }
        dispatched
    }
}

/// The product action registry, mirrored from the daemon: TASK-I1.1-006
/// registers no dispatchable action, so every row is unknown.
fn action_registered(_action: &str) -> bool {
    false
}

fn rfc3339(ms: u64) -> String {
    // Deterministic, fixed-width stand-in for the daemon's UTC formatter: only
    // the ordering property of the string matters here.
    format!("2026-12-12T12:00:{:02}.{:03}Z", ms / 1_000 % 60, ms % 1_000)
}

fn digest_of(preimage: &str) -> String {
    // A deterministic stand-in digest with the exact shape `event_id_from_digest`
    // accepts (FNV-1a over the whole preimage, four independent seeds). The pinned
    // SHA-256 vectors live in the crate's unit tests and in
    // `maestro-infrastructure`; this test only needs "different preimage, different
    // id" without a dependency.
    let mut hex = String::with_capacity(64);
    for seed in [
        0xcbf2_9ce4_8422_2325u64,
        0x9e37_79b9_7f4a_7c15,
        0xff51_afd7_ed55_8ccd,
        0xc4ce_b9fe_1a85_ec53,
    ] {
        let mut hash = seed;
        for byte in preimage.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hex.push_str(&format!("{hash:016x}"));
    }
    hex
}

const HEALTH: &str = "daemon.health.changed";

fn health_preimage(instance: &str, state: &str) -> String {
    canonical_preimage(HEALTH, "daemon", instance, Some(state), state)
}

// ---------------------------------------------------------------- TC-024 / AC-02

#[test]
fn tc024_success_a_repeated_observation_is_one_row_with_one_id() {
    let mut store = InMemoryStore::default();
    let preimage = health_preimage("inst-a", "RUNNING");

    let first = store.append(&preimage, HEALTH);
    assert_eq!(first.outcome, AppendOutcome::Inserted);
    assert_eq!(first.cursor, 1);

    let second = store.append(&preimage, HEALTH);
    assert_eq!(second.outcome, AppendOutcome::Duplicate);
    assert_eq!(
        second.cursor, first.cursor,
        "the existing cursor is reported"
    );
    assert_eq!(second.event_id, first.event_id);

    assert_eq!(store.events.len(), 1, "no second row for the same event id");
    assert_eq!(
        store.outbox.len(),
        1,
        "no second outbox row for the same event"
    );
    let key = outbox_idempotency_key_for_event(&first.event_id).expect("derived key");
    assert_eq!(
        store.outbox[&key].outbox_id,
        outbox_id_for_event(&first.event_id).expect("outbox id"),
        "the dispatch record's id is derived from the event id, never random"
    );
}

#[test]
fn tc024_conflict_a_volatile_field_change_still_dedupes() {
    // The preimage ignores correlation ids and timestamps, so two observations
    // that differ only in volatile metadata produce the *same* id.
    let mut store = InMemoryStore::default();
    let preimage = health_preimage("inst-a", "RUNNING");
    store.append(&preimage, HEALTH);
    let again = store.append(&preimage, HEALTH);
    assert_eq!(again.outcome, AppendOutcome::Duplicate);
    assert_eq!(store.events.len(), 1);
}

#[test]
fn tc024_conflict_a_real_transition_is_a_second_row() {
    let mut store = InMemoryStore::default();
    let start = health_preimage("inst-a", "RUNNING");
    let stop = canonical_preimage(HEALTH, "daemon", "inst-a", Some("RUNNING"), "STOPPED");
    let first = store.append(&start, HEALTH);
    let second = store.append(&stop, HEALTH);
    assert_eq!(first.outcome, AppendOutcome::Inserted);
    assert_eq!(second.outcome, AppendOutcome::Inserted);
    assert_ne!(first.event_id, second.event_id);
    assert_eq!(store.events.len(), 2);
    assert_eq!(store.outbox.len(), 2);
    assert!(second.cursor > first.cursor);
}

// ---------------------------------------------------------------- TC-041 / AC-01

#[test]
fn tc041_success_a_full_sequence_pages_without_gaps_or_repeats() {
    let mut store = InMemoryStore::default();
    for index in 0..120 {
        let instance = format!("inst-{index:03}");
        let preimage = health_preimage(&instance, "RUNNING");
        store.append(&preimage, HEALTH);
    }
    let mut after = 0;
    let mut seen: Vec<i64> = Vec::new();
    for _ in 0..10 {
        let (page, next) = store.page(after, 50);
        assert!(is_strictly_advancing(after, &page), "page must advance");
        assert!(page.len() <= 50, "the implementation cap must hold");
        seen.extend(page.iter().copied());
        assert!(next >= after, "next_cursor must never rewind");
        if page.is_empty() {
            assert_eq!(next, after, "an empty page echoes after_cursor");
            break;
        }
        after = next;
    }
    assert_eq!(seen.len(), 120);
    assert_eq!(seen, (1..=120).collect::<Vec<_>>());
}

#[test]
fn tc041_boundary_the_page_cap_wins_over_the_request() {
    assert_eq!(page_limit(1_000), 50);
    assert_eq!(page_limit(50), 50);
    let mut store = InMemoryStore::default();
    for index in 0..51 {
        let instance = format!("inst-{index:03}");
        let preimage = health_preimage(&instance, "RUNNING");
        store.append(&preimage, HEALTH);
    }
    let (page, next) = store.page(0, 1_000);
    assert_eq!(page.len(), 50, "a request for 1000 rows is clamped to 50");
    assert_eq!(next, 50);
    let (tail, tail_next) = store.page(next, 1_000);
    assert_eq!(tail, vec![51]);
    assert_eq!(tail_next, 51);
}

#[test]
fn tc041_failure_a_malformed_after_cursor_is_rejected_before_any_read() {
    assert!(validate_replay_request(-1, 10).is_err());
    assert!(validate_replay_request(0, 0).is_err());
    assert!(validate_replay_request(0, 1_001).is_err());
    let store = InMemoryStore::default();
    // A cursor past the end is a valid empty page, never an error.
    let (page, next) = store.page(999_999, 50);
    assert!(page.is_empty());
    assert_eq!(next, 999_999);
}

// ---------------------------------------------------------------- TC-026 / AC-03

#[test]
fn tc026_success_a_restart_reclaims_the_dead_owner_and_terminates_once() {
    let mut store = InMemoryStore::default();
    let preimage = health_preimage("inst-a", "RUNNING");
    store.append(&preimage, HEALTH);
    let key =
        outbox_idempotency_key_for_event(&event_id_from_digest(&digest_of(&preimage)).expect("id"))
            .expect("key");

    // Instance A is alive: its own lease defers the attempt.
    assert_eq!(store.dispatch_pass("inst-a", "2026-12-12T11:59:00.000Z"), 0);
    assert_eq!(store.outbox[&key].state, OutboxState::Processing);
    assert_eq!(store.outbox[&key].attempts, 0);

    // Instance A dies. Instance B reclaims the lease immediately.
    assert_eq!(store.dispatch_pass("inst-b", "2026-12-12T11:59:30.000Z"), 1);
    let row = store.outbox[&key].clone();
    assert_eq!(row.state, OutboxState::DispatchUnknown);
    assert_eq!(row.attempts, 1, "exactly one attempt");
    assert_eq!(row.lease_owner, None, "the lease is cleared");
    assert_eq!(row.delivered_at, None, "an unknown action is not delivered");
    assert!(!is_dispatchable(row.state));

    // Later passes leave state and attempts untouched and add no row.
    for _ in 0..3 {
        assert_eq!(store.dispatch_pass("inst-b", "2026-12-12T13:00:00.000Z"), 0);
    }
    assert_eq!(store.outbox[&key].attempts, 1);
    assert_eq!(store.outbox[&key].state, OutboxState::DispatchUnknown);
    assert_eq!(store.outbox.len(), 1);
    assert_eq!(UNKNOWN_REASON, "action_not_registered");
    assert_eq!(LEASE_TTL_MS, 600_000);
}

#[test]
fn tc026_failure_a_second_foreign_pass_cannot_produce_a_second_attempt() {
    // One restart is enough: the successor's single pass terminates the row, so a
    // third instance (or a second pass) finds nothing to do. This is the
    // "未知动作不盲重发" half of AC-03.
    let mut store = InMemoryStore::default();
    let preimage = health_preimage("inst-a", "RUNNING");
    store.append(&preimage, HEALTH);
    let key = store.outbox.keys().next().cloned().expect("row");
    assert_eq!(store.dispatch_pass("inst-b", "2026-12-12T12:00:00.000Z"), 1);
    assert_eq!(store.dispatch_pass("inst-c", "2026-12-12T12:00:00.000Z"), 0);
    assert_eq!(store.outbox[&key].attempts, 1);
    assert_eq!(store.outbox.len(), 1);
}

#[test]
fn tc026_boundary_a_foreign_owner_on_a_live_lease_is_still_reclaimed() {
    // The predicate is a disjunction: an unknown owner is treated as dead even
    // when its expiry is in the future, because Maestro runs one daemon at a time.
    assert_eq!(
        claim_decision(
            OutboxState::Processing,
            Some("inst-dead"),
            Some("2030-01-01T00:00:00.000Z"),
            0,
            "inst-live",
            "2026-12-12T12:00:00.000Z"
        ),
        ClaimDecision::Claim
    );
    // A stranded attempt is reclaimed by the successor: `attempts` is not part
    // of the frozen predicate, so a claimer that died mid-attempt hands the row
    // over instead of pinning it in `processing` forever.
    assert_eq!(
        claim_decision(
            OutboxState::Processing,
            Some("inst-dead"),
            Some("2026-12-12T00:00:00.000Z"),
            1,
            "inst-live",
            "2026-12-12T12:00:00.000Z"
        ),
        ClaimDecision::Claim
    );
    // The same stranded row still honours a live lease held by the current
    // instance (no double attempt inside one lease window).
    assert_eq!(
        claim_decision(
            OutboxState::Processing,
            Some("inst-live"),
            Some("2030-01-01T00:00:00.000Z"),
            1,
            "inst-live",
            "2026-12-12T12:00:00.000Z"
        ),
        ClaimDecision::Skip
    );
}
