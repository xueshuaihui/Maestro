//! In-memory event log with a strictly increasing cursor and `after_cursor` replay.
//!
//! This is the `TC-024` (Event 补拉) surface: a consumer that disconnects must be able to
//! resume from its last acknowledged cursor, receive every later event exactly once, and
//! deduplicate by `event_id` if a replay overlaps with live delivery.
//!
//! The Spike keeps the log in memory and bounded; durable storage is explicitly out of
//! scope for I0.1 (it belongs to TASK-I1.1-006).

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::util;

/// Retained events; older entries are dropped from the front to bound memory.
const MAX_RETAINED: usize = 4_096;

/// One event shaped after `ipc.schema.json#/$defs/EventEnvelope`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpikeEvent {
    pub event_id: String,
    pub cursor: i64,
    pub event_type: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub source: String,
    pub occurred_at: String,
    pub payload: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
}

/// Append-only log plus a condition variable for live subscribers.
pub struct EventLog {
    inner: Mutex<Vec<SpikeEvent>>,
    changed: Condvar,
    next_cursor: AtomicI64,
    total_appended: AtomicI64,
    dropped: AtomicI64,
}

impl EventLog {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Vec::new()),
            changed: Condvar::new(),
            next_cursor: AtomicI64::new(1),
            total_appended: AtomicI64::new(0),
            dropped: AtomicI64::new(0),
        }
    }

    /// Append an event and wake subscribers.
    pub fn append(
        &self,
        event_type: &str,
        aggregate_type: &str,
        aggregate_id: &str,
        payload: Value,
        correlation_id: Option<String>,
    ) -> SpikeEvent {
        let cursor = self.next_cursor.fetch_add(1, Ordering::SeqCst);
        let event = SpikeEvent {
            event_id: format!("evt_{:08}_{}", cursor, util::random_hex(4)),
            cursor,
            event_type: event_type.to_string(),
            aggregate_type: aggregate_type.to_string(),
            aggregate_id: aggregate_id.to_string(),
            source: "daemon".to_string(),
            occurred_at: util::rfc3339(util::now_unix()),
            payload,
            correlation_id,
        };
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.push(event.clone());
        if guard.len() > MAX_RETAINED {
            let overflow = guard.len() - MAX_RETAINED;
            guard.drain(0..overflow);
            self.dropped
                .fetch_add(overflow as i64, Ordering::SeqCst);
        }
        drop(guard);
        self.total_appended.fetch_add(1, Ordering::SeqCst);
        self.changed.notify_all();
        event
    }

    /// Replay events with `cursor > after_cursor`, up to `limit`.
    pub fn after(&self, after_cursor: i64, limit: usize) -> Vec<SpikeEvent> {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard
            .iter()
            .filter(|e| e.cursor > after_cursor)
            .take(limit)
            .cloned()
            .collect()
    }

    /// Return pending events after `after_cursor`; if there are none, wait up to `timeout`.
    pub fn wait_after(&self, after_cursor: i64, timeout: Duration) -> Vec<SpikeEvent> {
        let collect = |guard: &Vec<SpikeEvent>| -> Vec<SpikeEvent> {
            guard
                .iter()
                .filter(|e| e.cursor > after_cursor)
                .cloned()
                .collect()
        };
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let pending = collect(&guard);
        if !pending.is_empty() {
            return pending;
        }
        let (guard, _) = match self.changed.wait_timeout(guard, timeout) {
            Ok(pair) => pair,
            Err(poisoned) => poisoned.into_inner(),
        };
        collect(&guard)
    }

    pub fn latest_cursor(&self) -> i64 {
        self.next_cursor.load(Ordering::SeqCst) - 1
    }

    pub fn total_appended(&self) -> i64 {
        self.total_appended.load(Ordering::SeqCst)
    }

    pub fn dropped(&self) -> i64 {
        self.dropped.load(Ordering::SeqCst)
    }
}

impl Default for EventLog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cursors_are_strictly_increasing() {
        let log = EventLog::new();
        let a = log.append("daemon.health.changed", "daemon", "d1", json!({}), None);
        let b = log.append("daemon.health.changed", "daemon", "d1", json!({}), None);
        assert!(b.cursor > a.cursor);
        assert_eq!(log.latest_cursor(), b.cursor);
    }

    #[test]
    fn after_cursor_skips_acknowledged_events() {
        let log = EventLog::new();
        for i in 0..5 {
            log.append("daemon.health.changed", "daemon", "d1", json!({"i": i}), None);
        }
        let replay = log.after(2, 10);
        assert_eq!(replay.len(), 3);
        assert!(replay.iter().all(|e| e.cursor > 2));
        assert_eq!(replay[0].cursor, 3);
    }

    #[test]
    fn limit_is_honoured() {
        let log = EventLog::new();
        for i in 0..10 {
            log.append("daemon.health.changed", "daemon", "d1", json!({"i": i}), None);
        }
        assert_eq!(log.after(0, 4).len(), 4);
    }

    #[test]
    fn replay_never_duplicates_event_ids() {
        let log = EventLog::new();
        for i in 0..6 {
            log.append("daemon.health.changed", "daemon", "d1", json!({"i": i}), None);
        }
        let first = log.after(0, 6);
        let second = log.after(first.last().map_or(0, |e| e.cursor), 6);
        assert!(second.is_empty());
        let mut ids: Vec<_> = first.iter().map(|e| e.event_id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 6);
    }

    #[test]
    fn wait_after_returns_immediately_when_data_exists() {
        let log = EventLog::new();
        log.append("daemon.health.changed", "daemon", "d1", json!({}), None);
        let batch = log.wait_after(0, Duration::from_millis(50));
        assert_eq!(batch.len(), 1);
    }
}
