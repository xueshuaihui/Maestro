//! TC-024 — Event 补拉: `after_cursor` replay with no duplicate projection.
//!
//! Every assertion runs against the real daemon over a real socket. Reconnection is
//! simulated by dropping the client and dialling again with the last acknowledged cursor,
//! which is exactly what the Desktop would do after a transport hiccup.

mod common;

use std::collections::HashSet;
use std::time::Duration;

use serde_json::{json, Value};

use maestro_ipc_spike::client::Client;
use maestro_ipc_spike::transport::TransportKind;

use common::start_daemon;

fn append_batch(daemon: &maestro_ipc_spike::server::Daemon, count: usize) {
    for index in 0..count {
        daemon.events.append(
            "daemon.health.changed",
            "daemon",
            "daemon-test",
            json!({"seq": index}),
            None,
        );
    }
}

fn cursor_of(event: &Value) -> i64 {
    event["cursor"].as_i64().expect("cursor field")
}

fn id_of(event: &Value) -> String {
    event["event_id"]
        .as_str()
        .expect("event_id field")
        .to_string()
}

#[test]
fn subscriber_receives_backlog_from_zero() {
    let (mut daemon, _runtime) = start_daemon("tc024-backlog", TransportKind::Uds);
    append_batch(&daemon, 3);

    let mut client = Client::connect(&daemon.handshake).expect("connect");
    client.authenticate(&daemon.handshake.token).expect("auth");
    let subscription = client
        .call("event.subscribe", json!({"after_cursor": 0}))
        .expect("subscribe");
    assert_eq!(subscription["state"], "active");

    let events = client
        .collect_events(0, 4, Duration::from_secs(3))
        .expect("collect");
    assert_eq!(events.len(), 4, "1 startup event + 3 appended events");

    let cursors: Vec<i64> = events.iter().map(cursor_of).collect();
    let mut sorted = cursors.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), cursors.len(), "cursors must be unique");
    assert!(
        cursors.windows(2).all(|pair| pair[1] > pair[0]),
        "cursors must be strictly increasing, got {cursors:?}"
    );

    daemon.stop();
}

#[test]
fn reconnect_resumes_from_last_acknowledged_cursor_without_gaps_or_duplicates() {
    let (mut daemon, _runtime) = start_daemon("tc024-resume", TransportKind::Uds);
    append_batch(&daemon, 2);

    // Session 1: consume everything available.
    let mut first_session = Client::connect(&daemon.handshake).expect("connect");
    first_session.authenticate(&daemon.handshake.token).expect("auth");
    first_session
        .call("event.subscribe", json!({"after_cursor": 0}))
        .expect("subscribe");
    let first_batch = first_session
        .collect_events(0, 3, Duration::from_secs(3))
        .expect("collect");
    assert_eq!(first_batch.len(), 3);
    let last_cursor = cursor_of(first_batch.last().expect("last"));
    let first_ids: HashSet<String> = first_batch.iter().map(id_of).collect();
    drop(first_session);

    // New events happen while the client is disconnected.
    append_batch(&daemon, 2);

    let mut second_session = Client::connect(&daemon.handshake).expect("connect");
    second_session
        .authenticate(&daemon.handshake.token)
        .expect("auth");
    second_session
        .call("event.subscribe", json!({"after_cursor": last_cursor}))
        .expect("subscribe");
    let second_batch = second_session
        .collect_events(last_cursor, 2, Duration::from_secs(3))
        .expect("collect");

    assert_eq!(second_batch.len(), 2, "only the events after the cursor");
    assert!(
        second_batch.iter().all(|event| cursor_of(event) > last_cursor),
        "resume must not replay acknowledged events"
    );
    let second_ids: HashSet<String> = second_batch.iter().map(id_of).collect();
    assert!(
        first_ids.is_disjoint(&second_ids),
        "event_id must never be delivered twice across a reconnect"
    );

    daemon.stop();
}

#[test]
fn replay_pages_advance_next_cursor() {
    let (mut daemon, _runtime) = start_daemon("tc024-pages", TransportKind::Uds);
    append_batch(&daemon, 9);

    let mut client = Client::connect(&daemon.handshake).expect("connect");
    client.authenticate(&daemon.handshake.token).expect("auth");

    let page1 = client
        .call("event.replay", json!({"after_cursor": 0, "limit": 4}))
        .expect("replay");
    assert_eq!(page1["events"].as_array().expect("array").len(), 4);
    assert_eq!(page1["next_cursor"], 4);

    let page2 = client
        .call("event.replay", json!({"after_cursor": 4, "limit": 4}))
        .expect("replay");
    let page2_events = page2["events"].as_array().expect("array");
    assert_eq!(page2_events.len(), 4);
    assert_eq!(page2["next_cursor"], 8);

    let page3 = client
        .call("event.replay", json!({"after_cursor": 8, "limit": 4}))
        .expect("replay");
    let page3_events = page3["events"].as_array().expect("array");
    assert_eq!(page3_events.len(), 2, "10 events total: 8 + 2 remain");
    assert_eq!(page3["next_cursor"], 10);
    assert_eq!(daemon.events.latest_cursor(), 10);

    // Replaying the same window twice must return the same identifiers, so a consumer can
    // deduplicate by event_id instead of silently projecting the same rows twice.
    let replay_again = client
        .call("event.replay", json!({"after_cursor": 0, "limit": 4}))
        .expect("replay");
    let ids_a: Vec<String> = page1["events"]
        .as_array()
        .expect("array")
        .iter()
        .map(id_of)
        .collect();
    let ids_b: Vec<String> = replay_again["events"]
        .as_array()
        .expect("array")
        .iter()
        .map(id_of)
        .collect();
    assert_eq!(ids_a, ids_b);

    daemon.stop();
}

#[test]
fn subscription_filter_only_delivers_requested_types() {
    let (mut daemon, _runtime) = start_daemon("tc024-filter", TransportKind::Loopback);
    daemon.events.append("other.event", "daemon", "d", json!({}), None);
    daemon
        .events
        .append("daemon.health.changed", "daemon", "d", json!({}), None);

    let mut client = Client::connect(&daemon.handshake).expect("connect");
    client.authenticate(&daemon.handshake.token).expect("auth");
    client
        .call(
            "event.subscribe",
            json!({"after_cursor": 0, "event_types": ["daemon.health.changed"]}),
        )
        .expect("subscribe");

    let events = client
        .collect_events(0, 2, Duration::from_secs(2))
        .expect("collect");
    assert!(!events.is_empty(), "the matching event must be delivered");
    assert!(events
        .iter()
        .all(|event| event["event_type"] == "daemon.health.changed"));

    daemon.stop();
}
