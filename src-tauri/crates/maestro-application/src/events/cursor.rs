//! Cursor pagination rules (TASK-I1.1-006, WP-01 / AC-01).
//!
//! `events.cursor` is `INTEGER PRIMARY KEY AUTOINCREMENT`, so insertion order
//! and cursor order agree and a cursor value is never reused. Paging is
//! therefore one statement — `WHERE cursor > ?1 ORDER BY cursor ASC LIMIT ?2` —
//! and the page's `next_cursor` is the last row's cursor. Two properties follow
//! from that, and both are asserted below:
//!
//! * **strictly increasing** — every row in a page is greater than the previous
//!   one, and greater than `after_cursor`;
//! * **monotonic** — `next_cursor` never goes backwards, and an empty page echoes
//!   `after_cursor` instead of resetting to 0.
//!
//! The contract lets a caller ask for up to 1000 rows (`$defs/EventReplay`), but
//! the observation budget is 800 ms end to end, so the implementation clamps every
//! page to [`IMPLEMENTATION_PAGE_LIMIT`] on the server side. The client cannot
//! widen it.

use std::fmt;

/// `contracts/ipc.schema.json#/$defs/EventReplay.properties.limit.maximum`.
pub const CONTRACT_PAGE_LIMIT: u32 = 1_000;

/// Implementation page cap. A replay is a diagnostics read inside the 800 ms
/// observation budget, so it is bounded well below the contract maximum.
pub const IMPLEMENTATION_PAGE_LIMIT: u32 = 50;

/// Why a replay request was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorError {
    NegativeAfterCursor,
    LimitOutOfRange,
}

impl CursorError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::NegativeAfterCursor => "EVENT_INVALID_AFTER_CURSOR",
            Self::LimitOutOfRange => "EVENT_INVALID_LIMIT",
        }
    }
}

impl fmt::Display for CursorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeAfterCursor => write!(f, "after_cursor must be >= 0"),
            Self::LimitOutOfRange => {
                write!(f, "limit must be 1..={CONTRACT_PAGE_LIMIT}")
            }
        }
    }
}

impl std::error::Error for CursorError {}

/// Validate the contract's own bounds (`after_cursor >= 0`, `limit 1..=1000`)
/// before the implementation cap is applied.
pub fn validate_replay_request(after_cursor: i64, limit: u32) -> Result<(), CursorError> {
    if after_cursor < 0 {
        return Err(CursorError::NegativeAfterCursor);
    }
    if limit == 0 || limit > CONTRACT_PAGE_LIMIT {
        return Err(CursorError::LimitOutOfRange);
    }
    Ok(())
}

/// The page size the store really uses: `min(limit, 50)`, never more.
pub fn page_limit(limit: u32) -> u32 {
    limit.min(IMPLEMENTATION_PAGE_LIMIT)
}

/// `next_cursor` for a page: the last row's cursor, or `after_cursor` for an
/// empty page. It can never move backwards, which is what makes "replay until
/// next_cursor stops advancing" terminate instead of looping.
pub fn next_cursor(after_cursor: i64, last_row_cursor: Option<i64>) -> i64 {
    match last_row_cursor {
        Some(cursor) if cursor > after_cursor => cursor,
        _ => after_cursor,
    }
}

/// Whether a page is strictly increasing and starts after `after_cursor`.
pub fn is_strictly_advancing(after_cursor: i64, cursors: &[i64]) -> bool {
    let mut previous = after_cursor;
    for cursor in cursors {
        if *cursor <= previous {
            return false;
        }
        previous = *cursor;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tc041_the_page_cap_is_fifty_not_the_contract_maximum() {
        assert_eq!(page_limit(1), 1);
        assert_eq!(page_limit(49), 49);
        assert_eq!(page_limit(50), 50);
        assert_eq!(page_limit(51), IMPLEMENTATION_PAGE_LIMIT);
        assert_eq!(page_limit(1_000), 50);
        assert_eq!(IMPLEMENTATION_PAGE_LIMIT, 50);
        const { assert!(IMPLEMENTATION_PAGE_LIMIT < CONTRACT_PAGE_LIMIT) };
    }

    #[test]
    fn tc041_malformed_replay_requests_are_rejected() {
        assert_eq!(
            validate_replay_request(-1, 10),
            Err(CursorError::NegativeAfterCursor)
        );
        assert_eq!(
            validate_replay_request(0, 0),
            Err(CursorError::LimitOutOfRange)
        );
        assert_eq!(
            validate_replay_request(0, 1_001),
            Err(CursorError::LimitOutOfRange)
        );
        assert_eq!(validate_replay_request(0, 1), Ok(()));
        assert_eq!(validate_replay_request(0, 1_000), Ok(()));
        assert_eq!(
            CursorError::NegativeAfterCursor.code(),
            "EVENT_INVALID_AFTER_CURSOR"
        );
        assert_eq!(CursorError::LimitOutOfRange.code(), "EVENT_INVALID_LIMIT");
    }

    #[test]
    fn tc041_next_cursor_never_moves_backwards() {
        assert_eq!(next_cursor(0, None), 0);
        assert_eq!(next_cursor(7, None), 7);
        assert_eq!(next_cursor(7, Some(9)), 9);
        // A page whose last cursor is not ahead of the request cannot rewind it.
        assert_eq!(next_cursor(9, Some(9)), 9);
        assert_eq!(next_cursor(9, Some(3)), 9);
        assert_eq!(next_cursor(999_999, None), 999_999);
    }

    #[test]
    fn tc041_pages_are_strictly_increasing_across_a_replay_sequence() {
        assert!(is_strictly_advancing(0, &[]));
        assert!(is_strictly_advancing(0, &[1, 2, 3]));
        assert!(is_strictly_advancing(3, &[4, 5]));
        assert!(!is_strictly_advancing(3, &[3, 4]));
        assert!(!is_strictly_advancing(3, &[4, 4]));
        assert!(!is_strictly_advancing(3, &[5, 4]));
    }
}
