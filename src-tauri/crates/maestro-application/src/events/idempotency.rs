//! Idempotency keys derived from committed facts (TASK-I1.1-006, WP-01).
//!
//! Nothing here reads a clock or a random source. An outbox row is enqueued for
//! one event, so both of its identifiers come from that event's deterministic id:
//!
//! | value | shape | why |
//! |---|---|---|
//! | `outbox.outbox_id` | `obx-<event_id>` | primary key, stable per event |
//! | `outbox.idempotency_key` | `idem-<event_id>` | `UNIQUE`, so a second append of the same event cannot enqueue a second row |
//!
//! A duplicate append therefore leaves exactly one outbox row behind, which is
//! the outbox half of AC-02: the event is deduplicated by `events.event_id` and
//! the enqueue by `outbox.idempotency_key`.

use super::event::is_event_id;

/// Prefix of an outbox row id.
pub const OUTBOX_ID_PREFIX: &str = "obx-";

/// Prefix of an outbox idempotency key.
pub const OUTBOX_KEY_PREFIX: &str = "idem-";

/// `obx-<event_id>`, or `None` when the id is not a derived event id.
pub fn outbox_id_for_event(event_id: &str) -> Option<String> {
    if !is_event_id(event_id) {
        return None;
    }
    Some(format!("{OUTBOX_ID_PREFIX}{event_id}"))
}

/// `idem-<event_id>`, or `None` when the id is not a derived event id.
pub fn outbox_idempotency_key_for_event(event_id: &str) -> Option<String> {
    if !is_event_id(event_id) {
        return None;
    }
    Some(format!("{OUTBOX_KEY_PREFIX}{event_id}"))
}

/// The `outbox.action` of a row produced by an event append.
///
/// TASK-I1.1-006 registers no product action, so the action token is the event
/// type itself: it is bounded, stable and already declared in
/// `contracts/events.yaml`. The registry lookup in the daemon therefore answers
/// "unknown" for every row, which is the honest skeleton shape.
pub fn action_for_event_type(event_type: &str) -> Option<String> {
    if event_type.trim().is_empty() {
        return None;
    }
    Some(event_type.to_string())
}

/// What a repeated command must do with its recorded idempotency row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandReplay {
    /// No row yet: perform the command once.
    Execute,
    /// Same key and same request hash: replay the recorded response.
    Replay,
    /// Same key, different request body.
    Conflict,
}

/// The same three-way decision for `command_idempotency`, keyed by request hash.
pub fn command_decision(existing_request_hash: Option<&str>, request_hash: &str) -> CommandReplay {
    match existing_request_hash {
        None => CommandReplay::Execute,
        Some(existing) if existing == request_hash => CommandReplay::Replay,
        Some(_) => CommandReplay::Conflict,
    }
}

/// Stable error code for the conflict branch (declared in `docs/10`).
pub const CONFLICT_CODE: &str = "IDEMPOTENCY_CONFLICT";

#[cfg(test)]
mod tests {
    use super::*;

    const EVENT_ID: &str = "evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168";

    #[test]
    fn tc024_outbox_identifiers_are_derived_from_the_event_id() {
        assert_eq!(
            outbox_id_for_event(EVENT_ID).expect("derived"),
            "obx-evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168"
        );
        assert_eq!(
            outbox_idempotency_key_for_event(EVENT_ID).expect("derived"),
            "idem-evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168"
        );
        // Deterministic: the same event always maps to the same key, so the
        // UNIQUE constraint absorbs a second enqueue.
        assert_eq!(
            outbox_idempotency_key_for_event(EVENT_ID),
            outbox_idempotency_key_for_event(EVENT_ID)
        );
    }

    #[test]
    fn tc024_a_foreign_id_cannot_be_used_as_an_event_id() {
        for bad in ["", "evt-", "obx-abc", "inst-1", "evt-ZZ"] {
            assert_eq!(outbox_id_for_event(bad), None, "{bad}");
            assert_eq!(outbox_idempotency_key_for_event(bad), None, "{bad}");
        }
    }

    #[test]
    fn tc024_the_action_token_is_the_event_type_and_is_bounded() {
        assert_eq!(
            action_for_event_type("daemon.health.changed").as_deref(),
            Some("daemon.health.changed")
        );
        assert_eq!(action_for_event_type(""), None);
        assert_eq!(action_for_event_type("  "), None);
    }

    #[test]
    fn tc041_command_idempotency_is_a_three_way_decision() {
        assert_eq!(command_decision(None, "h1"), CommandReplay::Execute);
        assert_eq!(command_decision(Some("h1"), "h1"), CommandReplay::Replay);
        assert_eq!(command_decision(Some("h1"), "h2"), CommandReplay::Conflict);
        assert_eq!(CONFLICT_CODE, "IDEMPOTENCY_CONFLICT");
    }
}
