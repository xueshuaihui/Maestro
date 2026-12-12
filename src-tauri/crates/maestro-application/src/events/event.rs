//! Deterministic event identity (TASK-I1.1-006, WP-01).
//!
//! An `event_id` is *derived*, never generated: the same committed fact always
//! maps to the same id, so a second append of the same fact is recognisable as a
//! duplicate by the `events.event_id UNIQUE` constraint alone.
//!
//! The derivation is deliberately split across the layer boundary:
//!
//! * **here** (zero dependencies) — the canonical preimage, a length-prefixed
//!   concatenation of the five immutable inputs, with fixed test vectors;
//! * **infrastructure** (`maestro-infrastructure::sqlite::events`) — SHA-256 of
//!   that preimage plus the `evt-` prefix, using the digest crate the SQLite
//!   layer already pins.
//!
//! Only immutable inputs are in the preimage. `correlation_id`, `causation_id`,
//! `heartbeat_seq` and `occurred_at` are volatile: two observations of the same
//! health state must collapse to one event, so none of them may change the id.

use std::fmt;

/// Prefix every event id carries.
pub const EVENT_ID_PREFIX: &str = "evt-";

/// Length of the lowercase hex SHA-256 digest that sits after the prefix.
pub const DIGEST_HEX_LEN: usize = 64;

/// The five immutable inputs, in canonical order. This list is the frozen
/// preimage definition; the fixed vectors in the tests pin the byte layout.
pub const CANONICAL_FIELDS: [&str; 5] = [
    "event_type",
    "aggregate_type",
    "aggregate_id",
    "previous_state",
    "state",
];

/// Why an identity could not be derived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventError {
    /// A required identity field was empty or whitespace only.
    EmptyField(&'static str),
    /// The digest handed in by the infrastructure layer is not 64 lowercase
    /// hex characters.
    InvalidDigest,
}

impl EventError {
    /// Stable code the daemon and the diagnostics screen may report.
    pub const fn code(self) -> &'static str {
        match self {
            Self::EmptyField(_) => "EVENT_INVALID_IDENTITY",
            Self::InvalidDigest => "EVENT_INVALID_DIGEST",
        }
    }
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "{field} must not be empty"),
            Self::InvalidDigest => write!(f, "digest must be {DIGEST_HEX_LEN} lowercase hex chars"),
        }
    }
}

impl std::error::Error for EventError {}

/// Outcome of one append attempt, as reported by the diagnostics projection.
///
/// * `Inserted` — this call created the row and owns its cursor.
/// * `Duplicate` — the id already existed; the existing cursor is reported and
///   nothing else was written (no second row, no second outbox enqueue).
/// * `Skipped` — nothing was attempted because the event store is not usable
///   (database not migrated yet, unstartable, or unreadable). Reported instead
///   of silently pretending a write happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendOutcome {
    Inserted,
    Duplicate,
    Skipped,
}

impl AppendOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inserted => "inserted",
            Self::Duplicate => "duplicate",
            Self::Skipped => "skipped",
        }
    }

    /// Map the repository's `INSERT ... ON CONFLICT DO NOTHING` result onto the
    /// service outcome. One boolean, one mapping, no second interpretation.
    pub fn from_inserted(inserted: bool) -> Self {
        if inserted {
            Self::Inserted
        } else {
            Self::Duplicate
        }
    }
}

/// One append result: the deterministic id, the outcome and the cursor that
/// belongs to that id (an existing one for `Duplicate`, `0` for `Skipped`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppendReport {
    pub event_id: String,
    pub outcome: AppendOutcome,
    pub cursor: i64,
}

impl AppendReport {
    pub fn inserted(event_id: impl Into<String>, cursor: i64) -> Self {
        Self {
            event_id: event_id.into(),
            outcome: AppendOutcome::Inserted,
            cursor,
        }
    }

    pub fn duplicate(event_id: impl Into<String>, cursor: i64) -> Self {
        Self {
            event_id: event_id.into(),
            outcome: AppendOutcome::Duplicate,
            cursor,
        }
    }

    /// A skipped observation still reports the id the fact *would* have, so the
    /// UI can reconcile the tuple it just observed with a later real insert.
    pub fn skipped(event_id: impl Into<String>) -> Self {
        Self {
            event_id: event_id.into(),
            outcome: AppendOutcome::Skipped,
            cursor: 0,
        }
    }

    pub fn with_outcome(event_id: impl Into<String>, outcome: AppendOutcome, cursor: i64) -> Self {
        Self {
            event_id: event_id.into(),
            outcome,
            cursor,
        }
    }
}

/// Reject an identity that cannot be a committed fact.
pub fn validate_identity(
    event_type: &str,
    aggregate_type: &str,
    aggregate_id: &str,
    state: &str,
) -> Result<(), EventError> {
    for (name, value) in [
        ("event_type", event_type),
        ("aggregate_type", aggregate_type),
        ("aggregate_id", aggregate_id),
        ("state", state),
    ] {
        if value.trim().is_empty() {
            return Err(EventError::EmptyField(name));
        }
    }
    Ok(())
}

/// Append one length-prefixed field. `<decimal byte length>:<bytes>` cannot be
/// ambiguous: the length decides where the field ends, so a value containing a
/// `:` or a digit cannot shift the remaining fields.
fn push_field(out: &mut String, value: &str) {
    out.push_str(&value.len().to_string());
    out.push(':');
    out.push_str(value);
}

/// The canonical preimage: `len:value` for each of [`CANONICAL_FIELDS`], in
/// order, with an absent `previous_state` encoded as the empty field (`0:`).
///
/// An absent and an empty previous state therefore collapse to the same bytes.
/// That is deliberate: neither is a distinguishable committed fact, and both
/// mean "this aggregate had no prior state".
pub fn canonical_preimage(
    event_type: &str,
    aggregate_type: &str,
    aggregate_id: &str,
    previous_state: Option<&str>,
    state: &str,
) -> String {
    let mut out = String::new();
    push_field(&mut out, event_type);
    push_field(&mut out, aggregate_type);
    push_field(&mut out, aggregate_id);
    push_field(&mut out, previous_state.unwrap_or(""));
    push_field(&mut out, state);
    out
}

/// Finish an id from the SHA-256 hex digest the infrastructure layer computed.
pub fn event_id_from_digest(digest_hex: &str) -> Result<String, EventError> {
    if digest_hex.len() != DIGEST_HEX_LEN
        || !digest_hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(EventError::InvalidDigest);
    }
    Ok(format!("{EVENT_ID_PREFIX}{digest_hex}"))
}

/// Whether `value` has the exact shape this module produces.
pub fn is_event_id(value: &str) -> bool {
    match value.strip_prefix(EVENT_ID_PREFIX) {
        Some(digest) => event_id_from_digest(digest).is_ok(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixed vectors: the byte layout of the preimage and the digest of that
    /// layout. The infrastructure layer pins the *same* digests, so a change to
    /// either half of the derivation breaks both sides.
    const V1_PREIMAGE: &str = "21:daemon.health.changed6:daemon6:inst-17:RUNNING7:RUNNING";
    const V1_DIGEST: &str = "61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168";
    const V2_PREIMAGE: &str =
        "23:outbox.dispatch.unknown6:outbox11:obx-evt-abc10:processing16:dispatch_unknown";
    const V2_DIGEST: &str = "88b418abd131caedf9f02bb10573b7ade726a783bc748221ebc27bb338f992f1";

    #[test]
    fn tc024_preimage_is_the_pinned_length_prefixed_layout() {
        assert_eq!(
            canonical_preimage(
                "daemon.health.changed",
                "daemon",
                "inst-1",
                Some("RUNNING"),
                "RUNNING"
            ),
            V1_PREIMAGE
        );
        assert_eq!(
            canonical_preimage(
                "outbox.dispatch.unknown",
                "outbox",
                "obx-evt-abc",
                Some("processing"),
                "dispatch_unknown"
            ),
            V2_PREIMAGE
        );
        // Absent and empty previous state are the same fact.
        assert_eq!(
            canonical_preimage("x", "y", "z", None, ""),
            canonical_preimage("x", "y", "z", Some(""), "")
        );
        assert_eq!(canonical_preimage("x", "y", "z", None, ""), "1:x1:y1:z0:0:");
    }

    #[test]
    fn tc024_event_id_is_the_pinned_digest_with_the_prefix() {
        assert_eq!(
            event_id_from_digest(V1_DIGEST).expect("valid digest"),
            "evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168"
        );
        assert_eq!(
            event_id_from_digest(V2_DIGEST).expect("valid digest"),
            "evt-88b418abd131caedf9f02bb10573b7ade726a783bc748221ebc27bb338f992f1"
        );
        assert!(is_event_id(&format!("evt-{V1_DIGEST}")));
    }

    #[test]
    fn tc024_the_digest_shape_is_checked_not_trusted() {
        for bad in [
            "",
            "61967267DD9EBA63CAF491A23188FDF3BE34851153FD0D7A6EEC861410961168",
            "61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec86141096116",
            "zz967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168",
        ] {
            assert_eq!(
                event_id_from_digest(bad),
                Err(EventError::InvalidDigest),
                "{bad}"
            );
        }
        assert_eq!(EventError::InvalidDigest.code(), "EVENT_INVALID_DIGEST");
        assert!(!is_event_id("evt-"));
        assert!(!is_event_id(
            "xevt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168"
        ));
    }

    #[test]
    fn tc024_volatile_fields_are_not_part_of_the_identity() {
        // The preimage is a pure function of the five immutable inputs: the
        // signature does not even accept a correlation id, a heartbeat sequence
        // or a timestamp, so none of them can leak into the id.
        let a = canonical_preimage(
            "daemon.health.changed",
            "daemon",
            "inst-1",
            Some("RUNNING"),
            "RUNNING",
        );
        let b = canonical_preimage(
            "daemon.health.changed",
            "daemon",
            "inst-1",
            Some("RUNNING"),
            "RUNNING",
        );
        assert_eq!(a, b);
        assert_eq!(CANONICAL_FIELDS.len(), 5);
        for volatile in [
            "correlation_id",
            "causation_id",
            "heartbeat_seq",
            "occurred_at",
        ] {
            assert!(
                !CANONICAL_FIELDS.contains(&volatile),
                "{volatile} must not be hashed"
            );
            assert!(!a.contains(volatile));
        }
    }

    #[test]
    fn tc024_empty_identity_is_rejected() {
        assert_eq!(
            validate_identity("", "daemon", "inst-1", "RUNNING"),
            Err(EventError::EmptyField("event_type"))
        );
        assert_eq!(
            validate_identity("daemon.health.changed", "   ", "inst-1", "RUNNING"),
            Err(EventError::EmptyField("aggregate_type"))
        );
        assert_eq!(
            validate_identity("daemon.health.changed", "daemon", "\t", "RUNNING"),
            Err(EventError::EmptyField("aggregate_id"))
        );
        assert_eq!(
            validate_identity("daemon.health.changed", "daemon", "inst-1", " "),
            Err(EventError::EmptyField("state"))
        );
        assert_eq!(
            validate_identity("daemon.health.changed", "daemon", "inst-1", "RUNNING"),
            Ok(())
        );
        assert_eq!(
            EventError::EmptyField("state").code(),
            "EVENT_INVALID_IDENTITY"
        );
    }

    #[test]
    fn tc024_outcome_tokens_are_stable() {
        assert_eq!(AppendOutcome::Inserted.as_str(), "inserted");
        assert_eq!(AppendOutcome::Duplicate.as_str(), "duplicate");
        assert_eq!(AppendOutcome::Skipped.as_str(), "skipped");
        assert_eq!(AppendOutcome::from_inserted(true), AppendOutcome::Inserted);
        assert_eq!(
            AppendOutcome::from_inserted(false),
            AppendOutcome::Duplicate
        );
        assert_eq!(AppendReport::skipped("evt-x").cursor, 0);
    }
}
