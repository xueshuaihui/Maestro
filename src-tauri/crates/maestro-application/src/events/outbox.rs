//! Outbox state machine and lease rules (TASK-I1.1-006, WP-01 / AC-03).
//!
//! The states are exactly the ones `contracts/schema.sql:672-688` allows:
//! `pending`, `processing`, `delivered`, `retry_wait`, `dispatch_unknown`,
//! `dead_letter`, `cancelled`. This module is the only place that decides what a
//! row may do next; the SQLite layer mirrors the same predicate in one `WHERE`
//! clause and is tested against these functions.
//!
//! Two rules carry AC-03:
//!
//! 1. **A lease is held by the instance that produced the row.** Enqueueing
//!    writes `state = processing`, `lease_owner = <this instance>`, `attempts = 0`
//!    and a lease expiry [`LEASE_TTL_MS`] ahead. The *attempt* happens on a later
//!    request tick, so the row is observable as `processing` with `attempts = 0`
//!    exactly as the frozen client scenario records it.
//! 2. **A lease is reclaimable when its owner cannot be alive or has expired** —
//!    `lease_expires_at < now OR lease_owner <> current_instance`. A restarted
//!    daemon therefore reclaims the previous instance's row immediately, while a
//!    live producer keeps its own lease until the window passes.
//!
//! An action that is not registered has exactly one terminal state,
//! [`OutboxState::DispatchUnknown`], and [`DispatchDecision::Unknown`] is the only
//! way to reach it: an unknown action is never retried, never re-queued and never
//! counted twice.

use std::fmt;

/// The seven `outbox.state` values of the frozen schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboxState {
    Pending,
    Processing,
    Delivered,
    DispatchUnknown,
    RetryWait,
    DeadLetter,
    Cancelled,
}

impl OutboxState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Delivered => "delivered",
            Self::DispatchUnknown => "dispatch_unknown",
            Self::RetryWait => "retry_wait",
            Self::DeadLetter => "dead_letter",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "processing" => Some(Self::Processing),
            "delivered" => Some(Self::Delivered),
            "dispatch_unknown" => Some(Self::DispatchUnknown),
            "retry_wait" => Some(Self::RetryWait),
            "dead_letter" => Some(Self::DeadLetter),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// Terminal states are never claimed again: no attempt, no new event, no
    /// change of `attempts`.
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Delivered | Self::DispatchUnknown | Self::DeadLetter | Self::Cancelled
        )
    }
}

/// How long a producing instance holds the dispatch lease before its own row
/// becomes reclaimable in place.
///
/// The window is a crash-recovery horizon, not a throughput knob: within it only
/// a *different* instance (a real restart) may take the row over, which is what
/// makes CLIENT-TASK-I1.1-006-03 observable — the row stays `processing` with
/// `attempts = 0` while the instance is alive, and the successor reclaims it
/// immediately. TASK-I1.1-006 registers no action, so every attempt terminates in
/// `dispatch_unknown` and no delivery latency depends on this value.
pub const LEASE_TTL_MS: u64 = 10 * 60 * 1_000;

/// Stable reason token for an action the registry does not know. It is the only/// value written into `outbox.last_error` and the `reason` of the single
/// `outbox.dispatch.unknown` event.
pub const UNKNOWN_REASON: &str = "action_not_registered";

/// Lease expiry for a claim taken at `now_ms`.
pub fn lease_expiry_ms(now_ms: u64) -> u64 {
    now_ms.saturating_add(LEASE_TTL_MS)
}

/// Whether the stored lease has expired at `now`.
///
/// Both values are RFC 3339 UTC strings with the same fixed width
/// (`YYYY-MM-DDTHH:MM:SS.mmmZ`), so byte order and time order agree. The daemon
/// only ever writes that format, and the reader never compares anything else.
pub fn lease_is_expired(lease_expires_at: Option<&str>, now: &str) -> bool {
    match lease_expires_at {
        None => true,
        Some(expires) => expires <= now,
    }
}

/// The reclaim predicate, stated once:
/// `lease_expires_at < now OR lease_owner <> current_instance`.
pub fn reclaim_predicate(
    lease_owner: Option<&str>,
    lease_expires_at: Option<&str>,
    current_instance: &str,
    now: &str,
) -> bool {
    match lease_owner {
        None => true,
        Some(owner) if owner != current_instance => true,
        Some(_) => lease_is_expired(lease_expires_at, now),
    }
}

/// What one dispatch pass decided about one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimDecision {
    /// Take the lease, add exactly one attempt and dispatch.
    Claim,
    /// Leave the row alone: it is terminal, or it is `processing` under a live
    /// lease held by *this* instance. `attempts` is never part of the decision —
    /// the reclaim predicate is the pure disjunction
    /// `lease_owner <> current_instance OR lease_expires_at <= now`.
    Skip,
}

/// Whether the given row may be claimed by `current_instance` at `now`.
///
/// * `pending` / `retry_wait` — due immediately, whatever their `attempts`.
/// * `processing` — reclaimable exactly when the predicate above holds (a
///   restart, the window passing, or an unleased orphan). `attempts` is not part
///   of the decision: a claimer that died between claiming and settling leaves
///   `attempts > 0` behind, and that stranded row must be taken over by the next
///   instance instead of sitting in `processing` forever. A live lease of the
///   current instance still defers the attempt.
/// * every terminal state — never.
pub fn claim_decision(
    state: OutboxState,
    lease_owner: Option<&str>,
    lease_expires_at: Option<&str>,
    _attempts: u32,
    current_instance: &str,
    now: &str,
) -> ClaimDecision {
    if state.is_terminal() {
        return ClaimDecision::Skip;
    }
    match state {
        OutboxState::Pending | OutboxState::RetryWait => ClaimDecision::Claim,
        OutboxState::Processing => {
            if reclaim_predicate(lease_owner, lease_expires_at, current_instance, now) {
                ClaimDecision::Claim
            } else {
                ClaimDecision::Skip
            }
        }
        _ => ClaimDecision::Skip,
    }
}

/// Attempt accounting: one claim is one attempt, never zero and never two.
pub fn attempts_after_claim(attempts: u32) -> u32 {
    attempts.saturating_add(1)
}

/// What the dispatcher does with a claimed action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchDecision {
    /// The registry knows the action; hand it to the real dispatcher.
    Deliver,
    /// The registry does not know the action: the row goes terminal at once.
    Unknown,
}

/// Decide from registry membership alone. There is no third branch: an action is
/// either deliverable or unknown, and "unknown" never turns into a retry.
pub fn dispatch_decision(action_registered: bool) -> DispatchDecision {
    if action_registered {
        DispatchDecision::Deliver
    } else {
        DispatchDecision::Unknown
    }
}

/// The state an unknown action lands in — always `dispatch_unknown`, so a later
/// pass sees a terminal row and leaves it (and its `attempts`) untouched.
pub const fn unknown_terminal_state() -> OutboxState {
    OutboxState::DispatchUnknown
}

/// The state a successful delivery lands in.
pub const fn delivered_terminal_state() -> OutboxState {
    OutboxState::Delivered
}

/// Whether a replay of the same row would still produce work.
pub fn is_dispatchable(state: OutboxState) -> bool {
    !state.is_terminal()
}

/// A stable, bounded description of a state for logs (never free text).
impl fmt::Display for OutboxState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-12T12:00:00.000Z";
    const SOON: &str = "2026-12-12T12:10:00.000Z";

    #[test]
    fn tc026_the_state_tokens_match_the_frozen_schema() {
        for state in [
            OutboxState::Pending,
            OutboxState::Processing,
            OutboxState::Delivered,
            OutboxState::DispatchUnknown,
            OutboxState::RetryWait,
            OutboxState::DeadLetter,
            OutboxState::Cancelled,
        ] {
            assert_eq!(OutboxState::parse(state.as_str()), Some(state));
        }
        assert_eq!(OutboxState::parse("done"), None);
        assert_eq!(OutboxState::parse(""), None);
    }

    #[test]
    fn tc026_terminal_states_are_never_claimed_again() {
        for state in [
            OutboxState::Delivered,
            OutboxState::DispatchUnknown,
            OutboxState::DeadLetter,
            OutboxState::Cancelled,
        ] {
            assert!(state.is_terminal());
            assert!(!is_dispatchable(state));
            for attempts in [0u32, 1, 7] {
                assert_eq!(
                    claim_decision(
                        state,
                        Some("inst-old"),
                        Some(SOON),
                        attempts,
                        "inst-new",
                        NOW
                    ),
                    ClaimDecision::Skip,
                    "{state} must never be claimed"
                );
            }
        }
        for state in [
            OutboxState::Pending,
            OutboxState::Processing,
            OutboxState::RetryWait,
        ] {
            assert!(!state.is_terminal());
            assert!(is_dispatchable(state));
        }
    }

    #[test]
    fn tc026_a_live_lease_of_the_current_instance_defers_the_attempt() {
        // The enqueue-time lease: owned by this instance, no attempt yet.
        assert_eq!(
            claim_decision(
                OutboxState::Processing,
                Some("inst-a"),
                Some(SOON),
                0,
                "inst-a",
                NOW
            ),
            ClaimDecision::Skip
        );
    }

    #[test]
    fn tc026_a_dead_owner_lease_is_reclaimed_immediately() {
        // A restarted instance holds the same row: the owner is gone, so no
        // waiting for the window is required.
        assert_eq!(
            claim_decision(
                OutboxState::Processing,
                Some("inst-a"),
                Some(SOON),
                0,
                "inst-b",
                NOW
            ),
            ClaimDecision::Claim
        );
        // No owner at all (a row that was never leased).
        assert_eq!(
            claim_decision(OutboxState::Processing, None, None, 0, "inst-b", NOW),
            ClaimDecision::Claim
        );
    }

    #[test]
    fn tc026_an_expired_lease_of_the_same_instance_is_reclaimed_in_place() {
        assert_eq!(
            claim_decision(
                OutboxState::Processing,
                Some("inst-a"),
                Some("2026-12-12T11:59:59.000Z"),
                0,
                "inst-a",
                NOW
            ),
            ClaimDecision::Claim
        );
        // Exactly at the boundary the lease is already expired.
        assert!(lease_is_expired(Some(NOW), NOW));
        assert!(!lease_is_expired(Some(SOON), NOW));
        assert!(lease_is_expired(None, NOW));
    }

    #[test]
    fn tc026_a_stranded_attempt_is_reclaimed_under_the_frozen_predicate() {
        // A claimer that died between claiming (`attempts = 1`) and settling
        // leaves the row `processing`. The frozen disjunction does not look at
        // `attempts`, so the successor takes the row over instead of leaving it
        // stranded; a live lease of the current instance still defers it.
        assert_eq!(
            claim_decision(
                OutboxState::Processing,
                Some("inst-a"),
                Some("2026-12-12T11:00:00.000Z"),
                1,
                "inst-b",
                NOW
            ),
            ClaimDecision::Claim
        );
        assert_eq!(
            claim_decision(
                OutboxState::Processing,
                Some("inst-a"),
                Some(SOON),
                1,
                "inst-a",
                NOW
            ),
            ClaimDecision::Skip
        );
        assert_eq!(attempts_after_claim(0), 1);
        assert_eq!(attempts_after_claim(1), 2);
        assert_eq!(attempts_after_claim(u32::MAX), u32::MAX);
    }

    #[test]
    fn tc026_pending_and_retry_wait_are_due_regardless_of_lease() {
        for state in [OutboxState::Pending, OutboxState::RetryWait] {
            assert_eq!(
                claim_decision(state, Some("inst-a"), Some(SOON), 0, "inst-a", NOW),
                ClaimDecision::Claim
            );
            assert_eq!(
                claim_decision(state, None, None, 3, "inst-a", NOW),
                ClaimDecision::Claim
            );
        }
    }

    #[test]
    fn tc026_an_unknown_action_has_exactly_one_terminal_state() {
        assert_eq!(dispatch_decision(false), DispatchDecision::Unknown);
        assert_eq!(dispatch_decision(true), DispatchDecision::Deliver);
        assert_eq!(unknown_terminal_state(), OutboxState::DispatchUnknown);
        assert!(unknown_terminal_state().is_terminal());
        assert_eq!(delivered_terminal_state(), OutboxState::Delivered);
        assert_eq!(UNKNOWN_REASON, "action_not_registered");
    }

    #[test]
    fn tc026_the_reclaim_predicate_is_the_frozen_disjunction() {
        // owner != current
        assert!(reclaim_predicate(Some("inst-a"), Some(SOON), "inst-b", NOW));
        // owner == current, expired
        assert!(reclaim_predicate(
            Some("inst-a"),
            Some("2026-12-12T11:00:00.000Z"),
            "inst-a",
            NOW
        ));
        // owner == current, still live
        assert!(!reclaim_predicate(
            Some("inst-a"),
            Some(SOON),
            "inst-a",
            NOW
        ));
        // no owner, no expiry
        assert!(reclaim_predicate(None, None, "inst-a", NOW));
        assert_eq!(lease_expiry_ms(1_000), 1_000 + LEASE_TTL_MS);
    }
}
