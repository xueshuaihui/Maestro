//! V6 boundary probe (G-E2E / OS-host): the serialised `event.replay` payload
//! the desktop layer hands to the frontend must carry no `null` for fields the
//! daemon omitted.
//!
//! Method: the captured bytes are the REAL `event.replay` result of the REAL
//! release daemon (`state/V6-real-daemon-page.json`). They are parsed into
//! `maestro_desktop::EventPageView` — the exact return type of the Tauri command
//! `event.replay` (`src-tauri/desktop/src/lib.rs:672`) — and serialised with the
//! same `serde`/`serde_json` path Tauri uses to deliver a command result to the
//! webview. Nothing is re-implemented: the types and the derive are the desktop's.
//!
//! Built with rustc against the release rlib of the very binary under test.

use maestro_desktop::EventPageView;

fn main() {
    let path = std::env::args().nth(1).expect("usage: probe <daemon-page.json>");
    let raw = std::fs::read_to_string(&path).expect("read captured daemon page");
    let page: EventPageView = serde_json::from_str(&raw).expect("desktop view accepts the daemon page");
    let rows = page.events.len();
    let cursors: Vec<i64> = page.events.iter().map(|e| e.cursor).collect();

    let wire = serde_json::to_string(&page).expect("the desktop view serialises for the webview");
    let pretty = serde_json::to_value(&page).expect("value form");

    let mut failures: Vec<String> = Vec::new();
    if wire.contains(":null") {
        failures.push("serialised page contains a null value".to_string());
    }
    for key in ["schema_version", "contract_version", "causation_id", "correlation_id"] {
        if wire.contains(&format!("\"{key}\":")) && wire.contains(&format!("\"{key}\":null")) {
            failures.push(format!("{key} is emitted as null"));
        }
    }
    let reparsed: EventPageView =
        serde_json::from_str(&wire).expect("the wire form is still the declared shape");
    if reparsed != page {
        failures.push("wire form does not round-trip".to_string());
    }
    let input_had_ids = raw.contains("\"causation_id\"") && raw.contains("\"correlation_id\"");
    for event in &reparsed.events {
        if event.schema_version.is_some() || event.contract_version.is_some() {
            failures.push("a version materialised out of nothing".to_string());
            break;
        }
        if input_had_ids && (event.causation_id.is_none() || event.correlation_id.is_none()) {
            failures.push("an id the daemon DID send was dropped".to_string());
            break;
        }
    }
    let omitted_ok = !pretty["events"][0].as_object().unwrap().contains_key("schema_version")
        && !pretty["events"][0]
            .as_object()
            .unwrap()
            .contains_key("contract_version");
    if !omitted_ok {
        failures.push("an omitted optional key is present in the object form".to_string());
    }
    let null_count = wire.matches(":null").count();
    println!(
        "PROBE rows={rows} first_cursor={:?} last_cursor={:?} wire_bytes={} nulls={} schema_version_present={} contract_version_present={} causation_id_present={} input_had_ids={} failures={:?}",
        cursors.first(),
        cursors.last(),
        wire.len(),
        null_count,
        wire.contains("\"schema_version\""),
        wire.contains("\"contract_version\""),
        wire.contains("\"causation_id\""),
        input_had_ids,
        failures
    );
    println!("WIRE_FIRST_EVENT={}", serde_json::to_string(&pretty["events"][0]).unwrap());
    if !failures.is_empty() {
        std::process::exit(1);
    }
}
