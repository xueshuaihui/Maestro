//! Event store, outbox and cursor rules for TASK-I1.1-006.
//!
//! Dependency-free and IO-free (D-K7): no file, socket, clock or database is
//! touched here, so every rule below is testable as a pure function and the same
//! rules can be mirrored in SQL with a test that proves they agree.
//!
//! * [`event`] — deterministic `event_id` from the five immutable inputs, plus the
//!   append outcome vocabulary (`inserted` / `duplicate` / `skipped`).
//! * [`cursor`] — strictly increasing `cursor` paging, the monotonic
//!   `next_cursor`, and the implementation page cap of 50.
//! * [`outbox`] — the seven-state machine, the lease/reclaim predicate, attempt
//!   accounting and the single unknown-action decision.
//! * [`idempotency`] — the identifiers derived from one event id, so a duplicate
//!   append cannot enqueue a second outbox row.
//!
//! The event id's digest is computed by `maestro-infrastructure` (which already
//! pins `sha2`); this crate only fixes the preimage, so the two halves are pinned
//! against the same fixed vectors.

pub mod cursor;
pub mod event;
pub mod idempotency;
pub mod outbox;

pub use cursor::{
    is_strictly_advancing, next_cursor, page_limit, validate_replay_request, CursorError,
    CONTRACT_PAGE_LIMIT, IMPLEMENTATION_PAGE_LIMIT,
};
pub use event::{
    canonical_preimage, event_id_from_digest, is_event_id, validate_identity, AppendOutcome,
    AppendReport, EventError, CANONICAL_FIELDS, DIGEST_HEX_LEN, EVENT_ID_PREFIX,
};
pub use idempotency::{
    action_for_event_type, command_decision, outbox_id_for_event, outbox_idempotency_key_for_event,
    CommandReplay, CONFLICT_CODE, OUTBOX_ID_PREFIX, OUTBOX_KEY_PREFIX,
};
pub use outbox::{
    attempts_after_claim, claim_decision, delivered_terminal_state, dispatch_decision,
    is_dispatchable, lease_expiry_ms, lease_is_expired, reclaim_predicate, unknown_terminal_state,
    ClaimDecision, DispatchDecision, OutboxState, LEASE_TTL_MS, UNKNOWN_REASON,
};
