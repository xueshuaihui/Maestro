//! Minimal real Daemon (`<same exe> --daemon`).
//!
//! This is a real, separate OS process: it binds a real TCP loopback port,
//! publishes a runtime file, beats a real heartbeat, answers real JSON-RPC
//! frames taken from `contracts/ipc.schema.json`, and exits when its stdin pipe
//! closes (its parent died). Nothing here is simulated.
//!
//! Scope boundary (PCR-I1.1-015-003, D1; PCR-I1.1-003-002, D2): this process
//! now owns the TASK-I1.1-003 cross-process `InstanceLock`, taken before any
//! bind/publication and released only by its real owner. Crash backoff/restart
//! and zombie reaping remain out of scope.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use maestro_application::discovery as rule_scan;
use maestro_application::events as rule;
use maestro_daemon::supervisor::{
    causation_stage, correlation_fields, diagnostic_fields, sanitize_log_line, InstanceLock,
};
use maestro_infrastructure::sqlite::{
    Db, DbConfig, EventRepository, NewEvent, NewOutbox, OutboxRepository, OutboxRow, StoredEvent,
};
// TASK-I1.1-004 (ADR-0020 收敛路径): the frame reader, the strict JSON subset,
// the token comparison, the CommandEnvelope field-set validation and the
// response-shell encoding are owned by `maestro-ipc`. Desktop keeps only the
// 015 dispatch wiring; there is no second protocol implementation.
use maestro_ipc::envelope::{self as ipc_envelope, EnvelopeError};
use maestro_ipc::shell::{self as ipc_shell, FrameReadError};
use serde_json::{json, Map, Value};

use crate::artifacts::ArtifactRuntime;
use crate::assets::{AssetKind, AssetRuntime};
use crate::builtin_jobs::BuiltinJobsRuntime;
use crate::builtin_workflows::BuiltinWorkflowsRuntime;
use crate::client::{json_to_value, value_to_json};
use crate::db::{DbCommandError, DbRuntime};
use crate::defects::DefectRuntime;
use crate::discovery::DiscoveryRuntime;
use crate::dispatch::DispatchRuntime;
use crate::employees::EmployeeRuntime;
use crate::f3_capabilities::F3Runtime;
use crate::runtime::{
    now_ms, rfc3339_from_ms, write_runtime_atomic, DaemonRuntime, HEARTBEAT_INTERVAL_MS,
    RUNTIME_SCHEMA,
};
use crate::tasks::TaskRuntime;
use crate::v2_launch::V2LaunchRuntime;
use crate::work_items::WorkItemRuntime;
use crate::workspaces::WorkspaceRuntime;
use maestro_ipc::constant_time_eq;

/// How long a client may take to send a frame before the socket is dropped.
const FRAME_READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Grace period between writing the response and terminating, so the last
/// bytes really reach the client instead of dying with the process.
const RESPONSE_FLUSH_DELAY: Duration = Duration::from_millis(80);

struct DaemonConfig {
    runtime_dir: PathBuf,
    parent_pid: u32,
    session_id: String,
    /// Overrides the database root (tests only). Production derives it from the
    /// parent of `--runtime-dir`, which is 015's per-user app data directory.
    db_dir: Option<PathBuf>,
}

/// Identity of this daemon instance. Every value is produced by the process
/// itself; the desktop only ever projects what it receives over IPC.
struct Node {
    config: DaemonConfig,
    instance_id: String,
    token: String,
    pid: u32,
    port: u16,
    started_at: String,
    started_at_ms: u64,
}

#[derive(Default)]
struct Seq {
    heartbeat_seq: u64,
    last_idempotency_key: Option<String>,
    stopped: bool,
}

type Shared = Arc<Mutex<Seq>>;

// ---------------------------------------------------------------------------
// Event store + outbox (TASK-I1.1-006)
//
// The daemon owns both: every real health transition appends one
// `daemon.health.changed` fact and enqueues its outbox row in the same
// transaction, every observation reports what happened, and the single dispatch
// pass per observation tick turns an unregistered action into one terminal
// `dispatch_unknown` row plus one `outbox.dispatch.unknown` event.
//
// Nothing here runs on a timer: a pass only happens inside a request. The
// shutdown path deliberately does not drain the outbox, which is what makes the
// interrupted-lease recovery in CLIENT-TASK-I1.1-006-03 a natural consequence
// instead of a rehearsal.
// ---------------------------------------------------------------------------

const HEALTH_EVENT_TYPE: &str = "daemon.health.changed";
const UNKNOWN_EVENT_TYPE: &str = "outbox.dispatch.unknown";
const HEALTH_AGGREGATE_TYPE: &str = "daemon";
const OUTBOX_AGGREGATE_TYPE: &str = "outbox";
const EVENT_SOURCE: &str = "maestro-daemon";
const STATE_RUNNING: &str = "RUNNING";
const STATE_STOPPED: &str = "STOPPED";
const OUTBOX_PROJECTION_LIMIT: u32 = 10;
const EVENT_STORE_UNAVAILABLE: &str = "EVENT_STORE_UNAVAILABLE";

/// The outbox action registry. TASK-I1.1-006 registers **no** product action, so
/// every enqueued action is unknown and terminates in `dispatch_unknown`. The
/// slice is the single place a later task adds a real action to.
fn action_registry() -> &'static [&'static str] {
    &[]
}

fn action_registered(action: &str) -> bool {
    action_registry().contains(&action)
}

/// One append attempt, as projected onto `system.getStatus.last_append`.
#[derive(Debug, Clone)]
struct LastAppendProjection {
    event_id: String,
    outcome: &'static str,
    cursor: i64,
}

/// One outbox row, as projected onto `system.getStatus.outbox`.
///
/// Bounded fields only: no `payload_json`, no `last_error` text and no free text.
#[derive(Debug, Clone)]
struct OutboxProjection {
    outbox_id: String,
    action: String,
    state: String,
    attempts: u32,
    lease_owner_present: bool,
    delivered_at: Option<String>,
}

/// What one observation produced: the cursor, the append outcome and the
/// bounded outbox projection — all read *before* the dispatch pass, so the tick
/// that enqueues a row still shows it as `processing` with `attempts = 0`.
///
/// That read order is the frozen one (plan `client_validation`, scenario
/// `CLIENT-TASK-I1.1-006-03`, step 2), so a row this tick settles from
/// `processing` to `dispatch_unknown` or `delivered` becomes visible on the next
/// request's projection, one tick later. The lag is deliberate: no background
/// timer may drive a dispatch (PCR constraint 5), and reading the projection
/// twice would make `event_cursor` / `last_append` (read pre-dispatch) and the
/// outbox one mixed snapshot. The client closes the gap by issuing one more real
/// `system.getStatus` after `event.replay` succeeds.
#[derive(Debug, Clone)]
struct EventObservation {
    event_cursor: i64,
    last_append: LastAppendProjection,
    outbox: Vec<OutboxProjection>,
}

/// Event store and outbox access for one daemon instance.
struct EventStoreRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl EventStoreRuntime {
    fn new(db_path: PathBuf, instance_id: String) -> Self {
        Self {
            db_path,
            instance_id,
        }
    }

    /// The live handle, or `None` when the database is missing, unstartable or
    /// not openable. Never creates the file: the event store appears with the
    /// first real migration.
    fn open(&self) -> Option<Db> {
        if !self.db_path.exists() {
            return None;
        }
        Db::open(&DbConfig::new(self.db_path.clone())).ok()
    }

    /// The last health state this store committed, or `RUNNING` when the store
    /// has no history at all (a first start is not a transition).
    fn last_state(&self, db: &Db) -> String {
        EventRepository::new(db)
            .latest_by_type(HEALTH_EVENT_TYPE)
            .ok()
            .flatten()
            .and_then(|event| serde_json::from_str::<Value>(&event.payload_json).ok())
            .and_then(|payload| {
                payload
                    .get("state")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| STATE_RUNNING.to_string())
    }

    /// Append the transition `last committed state -> state` and enqueue its
    /// outbox row in the same transaction.
    fn append_state(&self, db: &Db, correlation_id: &str, state: &str) -> LastAppendProjection {
        let previous = self.last_state(db);
        self.append_transition(db, correlation_id, &previous, state)
    }

    fn append_transition(
        &self,
        db: &Db,
        correlation_id: &str,
        previous: &str,
        state: &str,
    ) -> LastAppendProjection {
        let at = rfc3339_from_ms(now_ms());
        let (event, outbox) = health_event(&self.instance_id, previous, state, correlation_id, &at);
        match EventRepository::new(db).append_with_outbox(&event, Some(&outbox)) {
            Ok(record) => {
                let outcome = rule::AppendOutcome::from_inserted(record.inserted);
                log(&format!(
                    "[maestro-daemon] event={HEALTH_EVENT_TYPE} outcome={} event_id={} cursor={} aggregate_id={} correlation_id={} {}",
                    outcome.as_str(),
                    record.event_id,
                    record.cursor,
                    self.instance_id,
                    correlation_id,
                    causation_fields(correlation_id)
                ));
                LastAppendProjection {
                    event_id: record.event_id,
                    outcome: outcome.as_str(),
                    cursor: record.cursor,
                }
            }
            Err(error) => {
                log(&format!(
                    "[maestro-daemon] event={HEALTH_EVENT_TYPE} outcome=error code={} correlation_id={} {}",
                    error.code().as_str(),
                    correlation_id,
                    causation_fields(correlation_id)
                ));
                LastAppendProjection {
                    event_id: event.event_id(),
                    outcome: rule::AppendOutcome::Skipped.as_str(),
                    cursor: 0,
                }
            }
        }
    }

    /// One observation tick: try to append, project, then dispatch at most one
    /// due row. Every observation attempts the append and reports the outcome
    /// (`inserted` / `duplicate` / `skipped`).
    fn observe(&self, correlation_id: &str) -> EventObservation {
        let Some(db) = self.open() else {
            let at = rfc3339_from_ms(now_ms());
            let (event, _) = health_event(
                &self.instance_id,
                STATE_RUNNING,
                STATE_RUNNING,
                correlation_id,
                &at,
            );
            log(&format!(
                "[maestro-daemon] event={HEALTH_EVENT_TYPE} outcome=skipped reason=event_store_unavailable correlation_id={correlation_id} {}",
                causation_fields(correlation_id)
            ));
            return EventObservation {
                event_cursor: 0,
                last_append: LastAppendProjection {
                    event_id: event.event_id(),
                    outcome: rule::AppendOutcome::Skipped.as_str(),
                    cursor: 0,
                },
                outbox: Vec::new(),
            };
        };

        let last_append = self.append_state(&db, correlation_id, STATE_RUNNING);
        let event_cursor = EventRepository::new(&db).max_cursor().unwrap_or(0);
        let outbox = OutboxRepository::new(&db)
            .recent(OUTBOX_PROJECTION_LIMIT)
            .unwrap_or_default()
            .into_iter()
            .map(|row| OutboxProjection {
                outbox_id: row.outbox_id,
                action: row.action,
                state: row.state,
                attempts: row.attempts,
                lease_owner_present: row.lease_owner.is_some(),
                delivered_at: row.delivered_at,
            })
            .collect();
        let dispatched = self.dispatch_pass(&db, correlation_id);
        if dispatched > 0 {
            log(&format!(
                "[maestro-daemon] command=outbox.dispatch outcome=ok dispatched={dispatched} correlation_id={correlation_id} {}",
                causation_fields(correlation_id)
            ));
        }
        EventObservation {
            event_cursor,
            last_append,
            outbox,
        }
    }

    /// Append one real lifecycle transition outside the observation path (the
    /// graceful stop). Never drains the outbox.
    fn record_state(&self, correlation_id: &str, state: &str) -> Option<LastAppendProjection> {
        let db = self.open()?;
        Some(self.append_state(&db, correlation_id, state))
    }

    /// Startup recovery pass: hand every dead-owner or expired lease back so the
    /// next request tick can attempt it. Returns the reclaimed count.
    fn reclaim_dead_leases(&self, correlation_id: &str) -> u32 {
        let Some(db) = self.open() else {
            return 0;
        };
        let now = rfc3339_from_ms(now_ms());
        match OutboxRepository::new(&db).reclaim_dead_leases(&self.instance_id, &now) {
            Ok(count) => count,
            Err(error) => {
                log(&format!(
                    "[maestro-daemon] command=outbox.recovery outcome=error code={} correlation_id={correlation_id}",
                    error.code().as_str()
                ));
                0
            }
        }
    }

    /// `event.replay`: one bounded, strictly increasing page.
    fn replay(&self, after_cursor: i64, limit: u32) -> Result<Value, &'static str> {
        let db = self.open().ok_or(EVENT_STORE_UNAVAILABLE)?;
        let page = EventRepository::new(&db)
            .page(after_cursor, rule::page_limit(limit))
            .map_err(|error| {
                log(&format!(
                    "[maestro-daemon] command=event.replay outcome=error code={}",
                    error.code().as_str()
                ));
                EVENT_STORE_UNAVAILABLE
            })?;
        let events: Vec<Value> = page.events.iter().map(event_envelope).collect();
        Ok(json!({ "events": events, "next_cursor": page.next_cursor }))
    }

    /// One dispatch pass: claim at most one due row and settle it.
    fn dispatch_pass(&self, db: &Db, correlation_id: &str) -> usize {
        let outbox = OutboxRepository::new(db);
        let now = rfc3339_from_ms(now_ms());
        let lease_expires_at = rfc3339_from_ms(now_ms().saturating_add(rule::LEASE_TTL_MS));
        let row = match outbox.claim_next(&self.instance_id, &now, &lease_expires_at) {
            Ok(row) => row,
            Err(error) => {
                log(&format!(
                    "[maestro-daemon] command=outbox.claim outcome=error code={} correlation_id={correlation_id}",
                    error.code().as_str()
                ));
                return 0;
            }
        };
        let Some(row) = row else {
            return 0;
        };

        match rule::dispatch_decision(action_registered(&row.action)) {
            // Unreachable while the registry is empty. Kept so "unknown" stays the
            // only alternative, and so a later task can register an action without
            // redesigning this pass.
            rule::DispatchDecision::Deliver => {
                match outbox.deliver(&row.outbox_id, &self.instance_id, &now) {
                    Ok(true) => {
                        log(&format!(
                            "[maestro-daemon] command=outbox.dispatch outcome=delivered outbox_id={} attempts={} correlation_id={correlation_id} {}",
                            row.outbox_id,
                            row.attempts,
                            causation_fields(correlation_id)
                        ));
                        1
                    }
                    Ok(false) => 0,
                    Err(error) => {
                        log(&format!(
                            "[maestro-daemon] command=outbox.dispatch outcome=error code={} outbox_id={} correlation_id={correlation_id}",
                            error.code().as_str(),
                            row.outbox_id
                        ));
                        0
                    }
                }
            }
            rule::DispatchDecision::Unknown => {
                let event = unknown_event(&row, correlation_id, &now);
                match outbox.mark_dispatch_unknown_and_append(
                    &row.outbox_id,
                    &self.instance_id,
                    rule::UNKNOWN_REASON,
                    &event,
                ) {
                    Ok(Some(record)) => {
                        log(&format!(
                            "[maestro-daemon] command=outbox.dispatch outcome=dispatch_unknown outbox_id={} attempts={} event_id={} cursor={} correlation_id={correlation_id} {}",
                            row.outbox_id,
                            row.attempts,
                            record.event.event_id,
                            record.event.cursor,
                            causation_fields(correlation_id)
                        ));
                        1
                    }
                    Ok(None) => 0,
                    Err(error) => {
                        log(&format!(
                            "[maestro-daemon] command=outbox.dispatch outcome=error code={} outbox_id={} correlation_id={correlation_id}",
                            error.code().as_str(),
                            row.outbox_id
                        ));
                        0
                    }
                }
            }
        }
    }
}

/// Additive event causation suffix for a log line that already carries the id.
fn causation_fields(correlation_id: &str) -> String {
    diagnostic_fields(correlation_id, causation_stage::EVENT)
}

/// One `daemon.health.changed` fact plus the outbox row that follows it.
fn health_event(
    instance_id: &str,
    previous: &str,
    state: &str,
    correlation_id: &str,
    at: &str,
) -> (NewEvent, NewOutbox) {
    let payload = json!({ "previous_state": previous, "state": state }).to_string();
    let event = NewEvent {
        event_type: HEALTH_EVENT_TYPE.to_string(),
        aggregate_type: HEALTH_AGGREGATE_TYPE.to_string(),
        aggregate_id: instance_id.to_string(),
        source: EVENT_SOURCE.to_string(),
        correlation_id: Some(correlation_id.to_string()),
        causation_id: Some(maestro_daemon::supervisor::causation_id_or_placeholder(
            correlation_id,
            causation_stage::EVENT,
        )),
        payload_json: payload.clone(),
        occurred_at: at.to_string(),
        recorded_at: at.to_string(),
        canonical_preimage: rule::canonical_preimage(
            HEALTH_EVENT_TYPE,
            HEALTH_AGGREGATE_TYPE,
            instance_id,
            Some(previous),
            state,
        ),
    };
    let outbox = outbox_row_for(&event, at, instance_id);
    (event, outbox)
}

/// The outbox row of one event: derived ids, the enqueue-time lease held by the
/// producing instance, and `attempts = 0` because the attempt happens later.
fn outbox_row_for(event: &NewEvent, at: &str, instance_id: &str) -> NewOutbox {
    let event_id = event.event_id();
    NewOutbox {
        outbox_id: rule::outbox_id_for_event(&event_id)
            .unwrap_or_else(|| format!("obx-{event_id}")),
        event_type: event.event_type.clone(),
        aggregate_type: event.aggregate_type.clone(),
        aggregate_id: event.aggregate_id.clone(),
        idempotency_key: rule::outbox_idempotency_key_for_event(&event_id)
            .unwrap_or_else(|| format!("idem-{event_id}")),
        payload_json: event.payload_json.clone(),
        state: maestro_infrastructure::sqlite::STATE_PROCESSING.to_string(),
        lease_owner: Some(instance_id.to_string()),
        lease_expires_at: Some(rfc3339_from_ms(now_ms().saturating_add(rule::LEASE_TTL_MS))),
        created_at: at.to_string(),
    }
}

/// The single `outbox.dispatch.unknown` fact for one row. Its id derives from
/// `(event_type, aggregate_id, processing, dispatch_unknown)`, so a second pass
/// over the same row could only produce a duplicate — and never reaches that far.
fn unknown_event(row: &OutboxRow, correlation_id: &str, at: &str) -> NewEvent {
    let payload = json!({
        "outbox_id": row.outbox_id,
        "idempotency_key": row.idempotency_key,
        "reason": rule::UNKNOWN_REASON,
    })
    .to_string();
    NewEvent {
        event_type: UNKNOWN_EVENT_TYPE.to_string(),
        aggregate_type: OUTBOX_AGGREGATE_TYPE.to_string(),
        aggregate_id: row.outbox_id.clone(),
        source: EVENT_SOURCE.to_string(),
        correlation_id: Some(correlation_id.to_string()),
        causation_id: Some(maestro_daemon::supervisor::causation_id_or_placeholder(
            correlation_id,
            causation_stage::EVENT,
        )),
        payload_json: payload,
        occurred_at: at.to_string(),
        recorded_at: at.to_string(),
        canonical_preimage: rule::canonical_preimage(
            UNKNOWN_EVENT_TYPE,
            OUTBOX_AGGREGATE_TYPE,
            &row.outbox_id,
            Some(maestro_infrastructure::sqlite::STATE_PROCESSING),
            maestro_infrastructure::sqlite::STATE_DISPATCH_UNKNOWN,
        ),
    }
}

/// One `EventEnvelope`. Only declared properties are emitted, because
/// `$defs/EventPage` is `additionalProperties: false`.
fn event_envelope(stored: &StoredEvent) -> Value {
    let payload = serde_json::from_str::<Value>(&stored.payload_json)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let mut map = Map::new();
    map.insert("event_id".into(), Value::from(stored.event_id.clone()));
    map.insert("cursor".into(), Value::from(stored.cursor));
    map.insert("event_type".into(), Value::from(stored.event_type.clone()));
    map.insert(
        "aggregate_type".into(),
        Value::from(stored.aggregate_type.clone()),
    );
    map.insert(
        "aggregate_id".into(),
        Value::from(stored.aggregate_id.clone()),
    );
    if let Some(correlation_id) = &stored.correlation_id {
        map.insert("correlation_id".into(), Value::from(correlation_id.clone()));
    }
    if let Some(causation_id) = &stored.causation_id {
        map.insert("causation_id".into(), Value::from(causation_id.clone()));
    }
    map.insert("source".into(), Value::from(stored.source.clone()));
    map.insert(
        "occurred_at".into(),
        Value::from(stored.occurred_at.clone()),
    );
    map.insert("payload".into(), payload);
    Value::Object(map)
}

fn random_u64() -> u64 {
    // `RandomState` is seeded from OS entropy by the standard library, which is
    // the only in-std randomness available without a third-party crate.
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(now_ms());
    hasher.finish()
}

fn random_token() -> String {
    format!("{:016x}{:016x}", random_u64(), random_u64())
}

fn log(line: &str) {
    // TASK-I1.1-010: one final desensitising pass; a closed stdout must never
    // panic the daemon, and a future error string must never leak a credential.
    let line = sanitize_log_line(line);
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
}

/// Additive Attempt line for a real DB command. Only stable method/outcome/code
/// tokens and the frozen metadata fields are written; no request value is.
fn attempt_log_line(method: &str, outcome: &str, code: &str, correlation_id: &str) -> String {
    format!(
        "[maestro-daemon] attempt={method} outcome={outcome} code={code} correlation_id={correlation_id} {}",
        diagnostic_fields(correlation_id, causation_stage::ATTEMPT)
    )
}

/// Correlation id used for the daemon's own lock operations. It is derived
/// only from the instance id this process generated; no token is involved.
fn lock_correlation_id(instance_id: &str) -> String {
    format!("cid-{instance_id}")
}

/// Returns `Some(exit_code)` when this process was started as a daemon.
pub fn maybe_run_from_args() -> Option<i32> {
    let mut rest = std::env::args().skip(1);
    if rest.next().as_deref() != Some("--daemon") {
        return None;
    }
    let mut runtime_dir: Option<PathBuf> = None;
    let mut parent_pid: Option<u32> = None;
    let mut session_id: Option<String> = None;
    let mut db_dir: Option<PathBuf> = None;
    while let Some(flag) = rest.next() {
        match flag.as_str() {
            "--runtime-dir" => runtime_dir = rest.next().map(PathBuf::from),
            "--parent-pid" => parent_pid = rest.next().and_then(|value| value.parse().ok()),
            "--session-id" => session_id = rest.next(),
            "--db-dir" => db_dir = rest.next().map(PathBuf::from),
            _ => {}
        }
    }
    let (Some(runtime_dir), Some(parent_pid), Some(session_id)) =
        (runtime_dir, parent_pid, session_id)
    else {
        log(&format!(
            "[maestro-daemon] outcome=error reason=daemon_arguments {}",
            correlation_fields("-", causation_stage::HOST)
        ));
        return Some(2);
    };
    Some(run(DaemonConfig {
        runtime_dir,
        parent_pid,
        session_id,
        db_dir,
    }))
}

fn run(config: DaemonConfig) -> i32 {
    let pid = std::process::id();
    let started_at_ms = now_ms();
    let instance_id = format!("inst-{pid:x}-{:x}", random_u64());
    let lock_cid = lock_correlation_id(&instance_id);

    // PCR-002: acquire the cross-process lock BEFORE binding or publishing.
    // A loser never opens a socket and never touches daemon.json, so the
    // publication and the running TCP port have exactly one real owner.
    let lock = match InstanceLock::acquire(&config.runtime_dir, &instance_id, &lock_cid) {
        Ok(lock) => Arc::new(lock),
        Err(failure) => {
            log(&format!(
                "[maestro-daemon] outcome=error reason=instance_lock_acquire_failed code={} instance_id={} {}",
                failure.code,
                instance_id,
                correlation_fields(&lock_cid, causation_stage::HOST)
            ));
            return 5;
        }
    };

    let listener = match TcpListener::bind(("127.0.0.1", 0)) {
        Ok(listener) => listener,
        Err(error) => {
            log(&format!(
                "[maestro-daemon] outcome=error reason=bind_failed detail={} {}",
                error.kind(),
                correlation_fields("-", causation_stage::HOST)
            ));
            let _ = lock.release(&lock_cid);
            return 3;
        }
    };
    // Loopback only: never bind a routable interface (PCR-002 §3.1).
    let port = match listener.local_addr() {
        Ok(address) => address.port(),
        Err(_) => {
            let _ = lock.release(&lock_cid);
            return 3;
        }
    };
    let node = Node {
        instance_id,
        token: random_token(),
        pid,
        port,
        started_at: rfc3339_from_ms(started_at_ms),
        started_at_ms,
        config,
    };
    let shared: Shared = Arc::new(Mutex::new(Seq::default()));

    // The database root is 015's per-user app data directory (the parent of
    // `runtime/`), so maestro.db, backups/, migrations/ and diagnostics/ live
    // next to the publication file. No new process/port/service is created.
    let db_root = node
        .config
        .db_dir
        .clone()
        .or_else(|| node.config.runtime_dir.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| node.config.runtime_dir.clone());
    let db = Arc::new(DbRuntime::new(db_root.clone()));
    // A crash can leave a `processing` idempotency row behind; the contract says
    // it becomes `unknown` at process start so a retry is allowed.
    db.recover_stale_processing();
    // TASK-I1.1-006 startup recovery pass, hooked beside the 005 recovery above:
    // every `processing` outbox row whose lease owner is gone (or whose lease has
    // expired) goes back to `pending` so the next request tick can attempt it.
    let event_store = Arc::new(EventStoreRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    // TASK-I1.1-013: discovery shares the same database file (db.rs:377), so the
    // four discovery tables and `command_idempotency` are the ones 005/006 own.
    let discovery = Arc::new(crate::discovery::DiscoveryRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    // M0 D5: work items share the same database file as discovery and 005/006.
    let work_items = Arc::new(WorkItemRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    // M0 D6: dispatch owns the same maestro.db handle; the ACP runner is the
    // real process launcher (only tests inject a scripted runner).
    let dispatch = Arc::new(DispatchRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    // M2: the asset runtime (role/team/workflow libraries) shares the same
    // maestro.db handle; it writes the already-existing asset tables.
    let assets = Arc::new(AssetRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    let employees = Arc::new(EmployeeRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    // S3-I: built-in job adoption shares the same maestro.db handle and writes
    // the existing employee / team membership / qualification tables.
    let builtin_jobs = Arc::new(BuiltinJobsRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    let builtin_workflows = Arc::new(BuiltinWorkflowsRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    let f3_capabilities = Arc::new(F3Runtime::new(db_root.join("maestro.db")));
    let tasks = Arc::new(TaskRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    let workspaces = Arc::new(WorkspaceRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    let artifacts = Arc::new(ArtifactRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    let defects = Arc::new(DefectRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    // V2.0: one-line launch plans + four-gate validation share the same db.
    let v2_launch = Arc::new(V2LaunchRuntime::new(
        db_root.join("maestro.db"),
        node.instance_id.clone(),
    ));
    let reclaimed = event_store.reclaim_dead_leases(&lock_cid);
    log(&format!(
        "[maestro-daemon] command=outbox.recovery outcome=ok reclaimed={reclaimed} instance_id={} {}",
        node.instance_id,
        correlation_fields(&lock_cid, causation_stage::HOST)
    ));

    if publish(&node, &shared, 0, false).is_err() {
        log(&format!(
            "[maestro-daemon] outcome=error reason=runtime_publish_failed {}",
            correlation_fields("-", causation_stage::HOST)
        ));
        let _ = lock.release(&lock_cid);
        return 4;
    }
    // Refresh only after a successful publication, so lock heartbeat and
    // publication owner never disagree. A failed refresh stops this process
    // instead of leaving a lock it can no longer prove it owns.
    if let Err(failure) = lock.refresh(&lock_cid) {
        log(&format!(
            "[maestro-daemon] outcome=error reason=instance_lock_refresh_failed code={} {}",
            failure.code,
            correlation_fields(&lock_cid, causation_stage::HOST)
        ));
        {
            let mut seq = shared.lock().unwrap_or_else(|poison| poison.into_inner());
            seq.stopped = true;
        }
        let _ = publish(&node, &shared, 0, true);
        let _ = lock.release(&lock_cid);
        return 4;
    }
    log(&format!(
        "[maestro-daemon] event=started instance_id={} pid={} parent_pid={} port={} {}",
        node.instance_id,
        node.pid,
        node.config.parent_pid,
        node.port,
        correlation_fields(&lock_cid, causation_stage::HOST)
    ));

    start_heartbeat(&node, &shared, Arc::clone(&lock));
    start_parent_watch(&node, &shared);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let node = Arc::new(NodeRef {
                    instance_id: node.instance_id.clone(),
                    token: node.token.clone(),
                    pid: node.pid,
                    parent_pid: node.config.parent_pid,
                    session_id: node.config.session_id.clone(),
                    port: node.port,
                    started_at: node.started_at.clone(),
                    started_at_ms: node.started_at_ms,
                    runtime_dir: node.config.runtime_dir.clone(),
                    db: Arc::clone(&db),
                    events: Arc::clone(&event_store),
                    discovery: Arc::clone(&discovery),
                    work_items: Arc::clone(&work_items),
                    dispatch: Arc::clone(&dispatch),
                    assets: Arc::clone(&assets),
                    employees: Arc::clone(&employees),
                    builtin_jobs: Arc::clone(&builtin_jobs),
                    builtin_workflows: Arc::clone(&builtin_workflows),
                    f3_capabilities: Arc::clone(&f3_capabilities),
                    tasks: Arc::clone(&tasks),
                    workspaces: Arc::clone(&workspaces),
                    artifacts: Arc::clone(&artifacts),
                    defects: Arc::clone(&defects),
                    v2_launch: Arc::clone(&v2_launch),
                });
                let shared = Arc::clone(&shared);
                thread::spawn(move || serve(stream, &node, &shared));
            }
            Err(_) => continue,
        }
    }
    0
}

/// Owned slice of `Node` that a connection thread can hold.
struct NodeRef {
    instance_id: String,
    token: String,
    pid: u32,
    parent_pid: u32,
    session_id: String,
    port: u16,
    started_at: String,
    started_at_ms: u64,
    runtime_dir: PathBuf,
    db: Arc<DbRuntime>,
    events: Arc<EventStoreRuntime>,
    /// TASK-I1.1-013: discovery reads/writes the same `maestro.db` handle.
    discovery: Arc<DiscoveryRuntime>,
    /// M0 D5: work item create/list share the same `maestro.db` handle.
    work_items: Arc<WorkItemRuntime>,
    /// M0 D6: ACP dispatch + workflow run / execution log reads.
    dispatch: Arc<DispatchRuntime>,
    /// M2: role / team / workflow asset libraries.
    assets: Arc<AssetRuntime>,
    /// M2 D2: employee library runtime (`employee.*` commands).
    employees: Arc<EmployeeRuntime>,
    /// S3-I/S4-I: built-in job catalog + adoption runtime (`builtinJob.list`,
    /// `builtinJob.adopt`).
    builtin_jobs: Arc<BuiltinJobsRuntime>,
    /// S2-I: built-in workflow catalog + adoption runtime
    /// (`builtinWorkflow.list`, `builtinWorkflow.adopt`).
    builtin_workflows: Arc<BuiltinWorkflowsRuntime>,
    /// F3 (contract 1.11.0, additive): binding / node role / manual CLI registration.
    f3_capabilities: Arc<F3Runtime>,
    /// M2 D4: development iteration + task claim runtime.
    tasks: Arc<TaskRuntime>,
    /// M3 D1: repository + Git worktree workspace runtime.
    workspaces: Arc<WorkspaceRuntime>,
    /// M3 D2: artifact registry + handoff runtime.
    artifacts: Arc<ArtifactRuntime>,
    /// M3 D3: defect + rework cycle runtime.
    defects: Arc<DefectRuntime>,
    /// V2.0 one-line launch (`execution.createPlan` / `execution.validatePlan`).
    v2_launch: Arc<V2LaunchRuntime>,
}

fn publish(node: &Node, shared: &Shared, port: u16, stopped: bool) -> std::io::Result<()> {
    let seq = shared.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut record = DaemonRuntime {
        schema: RUNTIME_SCHEMA.to_string(),
        instance_id: node.instance_id.clone(),
        pid: node.pid,
        parent_pid: node.config.parent_pid,
        session_id: node.config.session_id.clone(),
        port: if port == 0 { node.port } else { port },
        token: node.token.clone(),
        started_at: node.started_at.clone(),
        heartbeat_seq: seq.heartbeat_seq,
        heartbeat_at: rfc3339_from_ms(now_ms()),
        updated_at_ms: now_ms(),
        last_idempotency_key: seq.last_idempotency_key.clone(),
        stopped: stopped || seq.stopped,
    };
    if record.stopped {
        record.last_idempotency_key = seq.last_idempotency_key.clone();
    }
    write_runtime_atomic(&node.config.runtime_dir, &record)
}

fn start_heartbeat(node: &Node, shared: &Shared, lock: Arc<InstanceLock>) {
    let dir = node.config.runtime_dir.clone();
    let shared = Arc::clone(shared);
    let instance_id = node.instance_id.clone();
    let lock_cid = lock_correlation_id(&instance_id);
    let token = node.token.clone();
    let session_id = node.config.session_id.clone();
    let started_at = node.started_at.clone();
    let (pid, parent_pid, port) = (node.pid, node.config.parent_pid, node.port);
    thread::spawn(move || loop {
        thread::sleep(Duration::from_millis(HEARTBEAT_INTERVAL_MS));
        let mut seq = shared.lock().unwrap_or_else(|poison| poison.into_inner());
        if seq.stopped {
            return;
        }
        seq.heartbeat_seq = seq.heartbeat_seq.saturating_add(1);
        let record = DaemonRuntime {
            schema: RUNTIME_SCHEMA.to_string(),
            instance_id: instance_id.clone(),
            pid,
            parent_pid,
            session_id: session_id.clone(),
            port,
            token: token.clone(),
            started_at: started_at.clone(),
            heartbeat_seq: seq.heartbeat_seq,
            heartbeat_at: rfc3339_from_ms(now_ms()),
            updated_at_ms: now_ms(),
            last_idempotency_key: seq.last_idempotency_key.clone(),
            stopped: false,
        };
        let published = write_runtime_atomic(&dir, &record).is_ok();
        // Refresh only after a successful publication. If the lock is gone or
        // owned by someone else, stop beating: the publication then goes stale
        // naturally instead of reporting a health we cannot prove.
        if !published || lock.refresh(&lock_cid).is_err() {
            log(&format!(
                "[maestro-daemon] event=heartbeat_stopped reason=instance_lock_lost {}",
                correlation_fields("-", causation_stage::HOST)
            ));
            return;
        }
    });
}

/// Parent-death detection without `kill(pid, 0)` (which has no std equivalent on
/// Windows): the desktop holds the write end of our stdin, so EOF means it is
/// gone. The OS guarantees the pipe closes when the parent dies.
fn start_parent_watch(node: &Node, shared: &Shared) {
    let dir = node.config.runtime_dir.clone();
    let shared = Arc::clone(shared);
    let instance_id = node.instance_id.clone();
    let token = node.token.clone();
    let session_id = node.config.session_id.clone();
    let started_at = node.started_at.clone();
    let (pid, parent_pid, port) = (node.pid, node.config.parent_pid, node.port);
    thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut buffer = [0u8; 256];
        let closed = loop {
            match stdin.read(&mut buffer) {
                Ok(0) => break true,
                Ok(_) => continue,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break true,
            }
        };
        if !closed {
            return;
        }
        {
            let mut seq = shared.lock().unwrap_or_else(|poison| poison.into_inner());
            seq.stopped = true;
            let record = DaemonRuntime {
                schema: RUNTIME_SCHEMA.to_string(),
                instance_id,
                pid,
                parent_pid,
                session_id,
                port,
                token,
                started_at,
                heartbeat_seq: seq.heartbeat_seq,
                heartbeat_at: rfc3339_from_ms(now_ms()),
                updated_at_ms: now_ms(),
                last_idempotency_key: seq.last_idempotency_key.clone(),
                stopped: true,
            };
            let _ = write_runtime_atomic(&dir, &record);
        }
        // Stopped publication first. The OS advisory lock remains held until
        // the kernel tears this process down at exit, so no successor can
        // acquire/publish during the shutdown window (SEC2-03).
        log(&format!(
            "[maestro-daemon] event=parent_exit reason=stdin_eof outcome=ok {}",
            correlation_fields("-", causation_stage::HOST)
        ));
        std::process::exit(0);
    });
}

fn serve(stream: TcpStream, node: &NodeRef, shared: &Shared) {
    let _ = stream.set_read_timeout(Some(FRAME_READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(FRAME_READ_TIMEOUT));
    let Ok(reader_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader_stream);
    let mut writer = stream;
    loop {
        // maestro-ipc owns frame reading: the 64 KiB cap (measured on the line
        // including its terminator, the frozen rule) and strict UTF-8. The cap
        // also bounds the buffer, so a peer cannot grow it without limit.
        let line = match ipc_shell::read_frame(&mut reader) {
            Ok(line) => line,
            Err(FrameReadError::TooLarge) => {
                // PCR-002 §3.1: an oversized frame is answered once, then the
                // connection is dropped. Never leave it open for another frame.
                write_shell(
                    &mut writer,
                    &node.token,
                    &error_envelope(
                        Value::from(0),
                        "IPC_FRAME_TOO_LARGE",
                        "frame exceeds 64 KiB",
                        false,
                        None,
                    ),
                );
                return;
            }
            Err(FrameReadError::InvalidUtf8) => {
                // ADR-0008 freezes "one line of UTF-8 JSON" per frame: bytes
                // that are not valid UTF-8 are not a frame. The fixed
                // invalid-frame rejection carries no user data; the connection
                // stays open for the next frame.
                write_shell(
                    &mut writer,
                    &node.token,
                    &error_envelope(
                        Value::from(0),
                        "IPC_INVALID_FRAME",
                        "frame is not valid JSON",
                        false,
                        None,
                    ),
                );
                continue;
            }
            Err(_) => return, // EOF or socket error: nothing to answer
        };
        let text = line.trim_end_matches(['\r', '\n']);
        let response = dispatch(text, node, shared);
        write_shell(&mut writer, &node.token, &response);
        if shared.lock().map(|seq| seq.stopped).unwrap_or(false) {
            // Graceful stop already published `stopped=true`; give the client a
            // moment to read the response, then terminate for real.
            thread::sleep(RESPONSE_FLUSH_DELAY);
            std::process::exit(0);
        }
    }
}

/// Write one response frame through the maestro-ipc response shell.
///
/// PCR-002 §3.1: the contract envelope travels inside the private transport
/// shell. A bare JSON-RPC response is rejected by the client's strict shell
/// parser, which would make a healthy daemon look dead. The response `auth` is
/// only echoed for a successful call: a rejected peer must never learn the
/// real token from the rejection itself (the rule lives in the library).
fn write_shell(writer: &mut TcpStream, token: &str, response: &Value) {
    let response = value_to_json(response);
    // A shell we cannot encode is not a frame we can answer: drop silently.
    let Ok(mut payload) = ipc_shell::encode_response_shell(token, &response) else {
        return;
    };
    payload.push('\n');
    if writer.write_all(payload.as_bytes()).is_err() {
        return;
    }
    let _ = writer.flush();
}

/// Reject a malformed `db.*` request with a stable code and one audit line.
fn invalid_argument(id: Value, method: &str, correlation_id: &str, message: &str) -> Value {
    log(&format!(
        "[maestro-daemon] command={method} outcome=error code=IPC_INVALID_ARGUMENT correlation_id={correlation_id} {}",
        diagnostic_fields(correlation_id, causation_stage::COMMAND)
    ));
    error_envelope(
        id,
        "IPC_INVALID_ARGUMENT",
        message,
        false,
        Some(correlation_id),
    )
}

fn db_error_envelope(id: Value, error: &DbCommandError) -> Value {
    error_envelope(
        id,
        &error.code,
        &error.message,
        error.retryable,
        Some(&error.correlation_id),
    )
}

fn error_envelope(
    id: Value,
    code: &str,
    message: &str,
    retryable: bool,
    correlation_id: Option<&str>,
) -> Value {
    let mut error = Map::new();
    error.insert("code".into(), Value::from(code));
    error.insert("message".into(), Value::from(message));
    error.insert("retryable".into(), Value::from(retryable));
    if let Some(correlation_id) = correlation_id {
        error.insert("correlation_id".into(), Value::from(correlation_id));
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": Value::Object(error),
    })
}

fn success_envelope(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
        "contract_version": env!("MAESTRO_CONTRACT_VERSION"),
    })
}

fn dispatch(frame: &str, node: &NodeRef, shared: &Shared) -> Value {
    // Transport shell parsing (JSON subset, object checks, auth/id extraction)
    // comes from maestro-ipc and mirrors the frozen checks one-to-one.
    let incoming = match ipc_shell::parse_incoming(frame) {
        Ok(incoming) => incoming,
        Err(rejection) => {
            return error_envelope(
                Value::from(0),
                "IPC_INVALID_FRAME",
                rejection.message(),
                false,
                None,
            )
        }
    };
    let id = incoming
        .id
        .map(|id| json_to_value(&id))
        .unwrap_or(Value::from(0));
    let audit_id = id
        .as_str()
        .map(str::to_owned)
        .or_else(|| id.as_i64().map(|value| value.to_string()));

    // The token lives only in the transport shell: the contract envelopes are
    // `additionalProperties: false`, so it can never be smuggled inside them.
    // The comparison is maestro-ipc's constant-time byte-wise fold.
    let authorised = incoming
        .auth
        .as_deref()
        .map(|value| constant_time_eq(value, &node.token))
        .unwrap_or(false);
    if !authorised {
        return error_envelope(
            id,
            "IPC_UNAUTHORIZED",
            "transport token rejected",
            false,
            None,
        );
    }

    // CommandEnvelope field-set exactness and the jsonrpc version are
    // maestro-ipc's, with the frozen rejection wordings.
    match ipc_envelope::validate_command_envelope(&incoming.request) {
        Ok(()) => {}
        Err(EnvelopeError::UndeclaredField) => {
            return error_envelope(
                id,
                "IPC_INVALID_FRAME",
                "CommandEnvelope has an undeclared field",
                false,
                audit_id.as_deref(),
            );
        }
        Err(EnvelopeError::JsonrpcVersion) => {
            return error_envelope(
                id,
                "IPC_INVALID_FRAME",
                "jsonrpc must be \"2.0\"",
                false,
                audit_id.as_deref(),
            );
        }
        Err(_) => {
            return error_envelope(
                id,
                "IPC_INVALID_FRAME",
                "CommandEnvelope has an undeclared field",
                false,
                audit_id.as_deref(),
            );
        }
    }
    let request_value = json_to_value(&incoming.request);
    let request = request_value
        .as_object()
        .expect("parse_incoming guarantees the request envelope is an object");
    let correlation_id = match audit_id {
        Some(value) if value.len() >= 8 && value.len() <= 128 => value,
        _ => {
            return error_envelope(
                id,
                "IPC_INVALID_ARGUMENT",
                "id must be a correlation id of 8..=128 characters",
                false,
                None,
            )
        }
    };
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return error_envelope(
            id,
            "IPC_INVALID_ARGUMENT",
            "method must be a string",
            false,
            Some(&correlation_id),
        );
    };
    let params = match request.get("params") {
        Some(params) if params.is_object() => params,
        _ => {
            return error_envelope(
                id,
                "IPC_INVALID_ARGUMENT",
                "params must be an object",
                false,
                Some(&correlation_id),
            )
        }
    };

    match method {
        "system.getStatus" => {
            let params = params.as_object().expect("checked");
            if !params.is_empty() {
                // `$defs/Empty` is additionalProperties:false.
                return error_envelope(
                    id,
                    "IPC_INVALID_ARGUMENT",
                    "system.getStatus takes no parameters",
                    false,
                    Some(&correlation_id),
                );
            }
            // The heartbeat fields are read and the lock released before any
            // database work, so a slow event append can never stall the beat.
            let heartbeat_seq = {
                let seq = shared.lock().unwrap_or_else(|poison| poison.into_inner());
                seq.heartbeat_seq
            };
            // TASK-I1.1-006 observation tick: append the health fact (or report
            // the duplicate), project the bounded diagnostics extras, then run at
            // most one outbox dispatch pass. Every observation reports an outcome.
            let observation = node.events.observe(&correlation_id);
            let mut result = json!({
                "daemon_state": "RUNNING",
                "db_state": node.db.probe_state(),
                "active_runs": 0,
                "scan_state": "NOT_RUN",
                "reason": "ok",
                "instance_id": node.instance_id,
                "pid": node.pid,
                "parent_pid": node.parent_pid,
                "session_id": node.session_id,
                "started_at": node.started_at,
                "uptime_ms": now_ms().saturating_sub(node.started_at_ms),
                "heartbeat_seq": heartbeat_seq,
                "heartbeat_at": rfc3339_from_ms(now_ms()),
            });
            // Undeclared, additive, read-only, bounded and redacted diagnostics.
            // `$defs/SystemStatus` is `additionalProperties: true`, so these stay
            // inside the frozen contract and are registered for 1.7.1
            // formalisation in docs/10.
            result["event_cursor"] = Value::from(observation.event_cursor);
            result["last_append"] = json!({
                "event_id": observation.last_append.event_id,
                "outcome": observation.last_append.outcome,
                "cursor": observation.last_append.cursor,
            });
            result["outbox"] = Value::Array(
                observation
                    .outbox
                    .iter()
                    .map(|row| {
                        json!({
                            "outbox_id": row.outbox_id,
                            "action": row.action,
                            "state": row.state,
                            "attempts": row.attempts,
                            "lease_owner_present": row.lease_owner_present,
                            "delivered_at": row.delivered_at,
                        })
                    })
                    .collect(),
            );
            log(&format!(
                "[maestro-daemon] command=system.getStatus outcome=ok correlation_id={} instance_id={} heartbeat_seq={} state=RUNNING event_cursor={} append_outcome={} {}",
                correlation_id,
                node.instance_id,
                heartbeat_seq,
                observation.event_cursor,
                observation.last_append.outcome,
                diagnostic_fields(&correlation_id, causation_stage::COMMAND)
            ));
            success_envelope(id, result)
        }
        "system.shutdown" => {
            let params = params.as_object().expect("checked");
            let allowed = ["mode", "idempotency_key"];
            if params.keys().any(|key| !allowed.contains(&key.as_str())) {
                return error_envelope(
                    id,
                    "IPC_INVALID_ARGUMENT",
                    "ShutdownRequest has an undeclared field",
                    false,
                    Some(&correlation_id),
                );
            }
            let mode_ok = matches!(
                params.get("mode").and_then(Value::as_str),
                Some("graceful") | Some("force_after_confirmation")
            );
            let key = params
                .get("idempotency_key")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty());
            let (true, Some(key)) = (mode_ok, key) else {
                return error_envelope(
                    id,
                    "IPC_INVALID_ARGUMENT",
                    "system.shutdown requires mode and idempotency_key",
                    false,
                    Some(&correlation_id),
                );
            };
            let mut seq = shared.lock().unwrap_or_else(|poison| poison.into_inner());
            if seq.last_idempotency_key.as_deref() == Some(key) {
                // Same key: same outcome, and deliberately no second exit path.
                log(&format!(
                    "[maestro-daemon] command=system.shutdown outcome=duplicate correlation_id={} state=SHUTDOWN_ACCEPTED {}",
                    correlation_id,
                    diagnostic_fields(&correlation_id, causation_stage::COMMAND)
                ));
                return success_envelope(
                    id,
                    json!({
                        "state": "SHUTDOWN_ACCEPTED",
                        "message": "shutdown already accepted for this idempotency_key",
                    }),
                );
            }
            seq.last_idempotency_key = Some(key.to_string());
            seq.stopped = true;
            let record = DaemonRuntime {
                schema: RUNTIME_SCHEMA.to_string(),
                instance_id: node.instance_id.clone(),
                pid: node.pid,
                parent_pid: node.parent_pid,
                session_id: node.session_id.clone(),
                port: node.port,
                token: node.token.clone(),
                started_at: node.started_at.clone(),
                heartbeat_seq: seq.heartbeat_seq,
                heartbeat_at: rfc3339_from_ms(now_ms()),
                updated_at_ms: now_ms(),
                last_idempotency_key: Some(key.to_string()),
                stopped: true,
            };
            publish_record(&node.runtime_dir, record);
            // TASK-I1.1-006: the graceful stop is a real health transition, so it
            // appends RUNNING -> STOPPED (and enqueues that event's outbox row)
            // before answering. The outbox is deliberately NOT drained here: the
            // interrupted `processing` row is what the next instance reclaims.
            let _ = node.events.record_state(&correlation_id, STATE_STOPPED);
            // SEC2-03: the OS advisory lock stays held on this process's
            // descriptor until the real `process::exit(0)` below (80 ms after
            // the response flush). Do NOT call `release` here: doing so would
            // let a force-restart acquire and publish while this process is
            // still alive, creating a two-daemon window. The kernel releases
            // the lock atomically at exit, so no contender can win early.
            log(&format!(
                "[maestro-daemon] command=system.shutdown outcome=ok correlation_id={} instance_id={} state=STOPPED {}",
                correlation_id,
                node.instance_id,
                diagnostic_fields(&correlation_id, causation_stage::COMMAND)
            ));
            success_envelope(
                id,
                json!({
                    "state": "STOPPED",
                    "message": "daemon stopped by system.shutdown",
                }),
            )
        }
        "db.getStatus" => {
            let params = params.as_object().expect("checked");
            if !params.is_empty() {
                return invalid_argument(
                    id,
                    "db.getStatus",
                    &correlation_id,
                    "db.getStatus takes no parameters",
                );
            }
            match serde_json::to_value(node.db.get_status(&correlation_id)) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "db.getStatus",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "db.getStatus",
                        "error",
                        "IPC_ERROR",
                        &correlation_id,
                    ));
                    error_envelope(
                        id,
                        "IPC_ERROR",
                        &format!("cannot serialise db.getStatus: {error}"),
                        true,
                        Some(&correlation_id),
                    )
                }
            }
        }
        "db.migrate" => {
            let params = params.as_object().expect("checked");
            if let Some(extra) = params
                .keys()
                .find(|key| !["idempotency_key", "failure_injection"].contains(&key.as_str()))
            {
                return invalid_argument(
                    id,
                    "db.migrate",
                    &correlation_id,
                    &format!("DbMigrateRequest has an undeclared field: {extra}"),
                );
            }
            let Some(key) = params
                .get("idempotency_key")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
            else {
                return invalid_argument(
                    id,
                    "db.migrate",
                    &correlation_id,
                    "db.migrate requires a non-empty idempotency_key",
                );
            };
            let Some(injection) = params.get("failure_injection").and_then(Value::as_str) else {
                return invalid_argument(
                    id,
                    "db.migrate",
                    &correlation_id,
                    "db.migrate requires failure_injection",
                );
            };
            if !matches!(injection, "none" | "broken_initial") {
                return invalid_argument(
                    id,
                    "db.migrate",
                    &correlation_id,
                    "failure_injection must be \"none\" or \"broken_initial\"",
                );
            }
            match node.db.migrate(&correlation_id, key, injection) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "db.migrate",
                        "ok",
                        &result.state,
                        &correlation_id,
                    ));
                    match serde_json::to_value(result) {
                        Ok(result) => success_envelope(id, result),
                        Err(error) => error_envelope(
                            id,
                            "IPC_ERROR",
                            &format!("cannot serialise db.migrate: {error}"),
                            true,
                            Some(&correlation_id),
                        ),
                    }
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "db.migrate",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "db.backup" => {
            let params = params.as_object().expect("checked");
            if let Some(extra) = params
                .keys()
                .find(|key| !["idempotency_key"].contains(&key.as_str()))
            {
                return invalid_argument(
                    id,
                    "db.backup",
                    &correlation_id,
                    &format!("DbBackupRequest has an undeclared field: {extra}"),
                );
            }
            let Some(key) = params
                .get("idempotency_key")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
            else {
                return invalid_argument(
                    id,
                    "db.backup",
                    &correlation_id,
                    "db.backup requires a non-empty idempotency_key",
                );
            };
            match node.db.backup(&correlation_id, key) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "db.backup",
                        "ok",
                        &result.state,
                        &correlation_id,
                    ));
                    match serde_json::to_value(result) {
                        Ok(result) => success_envelope(id, result),
                        Err(error) => error_envelope(
                            id,
                            "IPC_ERROR",
                            &format!("cannot serialise db.backup: {error}"),
                            true,
                            Some(&correlation_id),
                        ),
                    }
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "db.backup",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "db.restore" => {
            let params = params.as_object().expect("checked");
            if let Some(extra) = params.keys().find(|key| {
                ![
                    "idempotency_key",
                    "backup_id",
                    "expected_version",
                    "confirm",
                ]
                .contains(&key.as_str())
            }) {
                return invalid_argument(
                    id,
                    "db.restore",
                    &correlation_id,
                    &format!("DbRestoreRequest has an undeclared field: {extra}"),
                );
            }
            let key = params
                .get("idempotency_key")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty());
            let backup_id = params
                .get("backup_id")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty());
            let expected_version = params
                .get("expected_version")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty());
            // The destructive confirmation is enforced here, on the server side;
            // the UI's disabled button is only the first line of defence.
            let confirmed = params.get("confirm").and_then(Value::as_bool) == Some(true);
            let (Some(key), Some(backup_id), Some(expected_version)) =
                (key, backup_id, expected_version)
            else {
                return invalid_argument(
                    id,
                    "db.restore",
                    &correlation_id,
                    "db.restore requires idempotency_key, backup_id and expected_version",
                );
            };
            if !confirmed {
                return invalid_argument(
                    id,
                    "db.restore",
                    &correlation_id,
                    "db.restore requires confirm: true",
                );
            }
            match node
                .db
                .restore(&correlation_id, key, backup_id, expected_version, true)
            {
                Ok(result) => {
                    log(&attempt_log_line(
                        "db.restore",
                        "ok",
                        &result.state,
                        &correlation_id,
                    ));
                    match serde_json::to_value(result) {
                        Ok(result) => success_envelope(id, result),
                        Err(error) => error_envelope(
                            id,
                            "IPC_ERROR",
                            &format!("cannot serialise db.restore: {error}"),
                            true,
                            Some(&correlation_id),
                        ),
                    }
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "db.restore",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        // TASK-I1.1-006: the only new dispatch arm, for the method that was
        // already declared in contracts/commands.yaml (194-198). Strict params,
        // bounded page, `EventPage` additionalProperties:false.
        "event.replay" => {
            let params = params.as_object().expect("checked");
            if let Some(extra) = params
                .keys()
                .find(|key| !["after_cursor", "limit"].contains(&key.as_str()))
            {
                return invalid_argument(
                    id,
                    "event.replay",
                    &correlation_id,
                    &format!("EventReplay has an undeclared field: {extra}"),
                );
            }
            let Some(after_cursor) = params.get("after_cursor").and_then(Value::as_i64) else {
                return invalid_argument(
                    id,
                    "event.replay",
                    &correlation_id,
                    "event.replay requires an integer after_cursor",
                );
            };
            let Some(limit) = params.get("limit").and_then(Value::as_i64) else {
                return invalid_argument(
                    id,
                    "event.replay",
                    &correlation_id,
                    "event.replay requires an integer limit",
                );
            };
            let limit = u32::try_from(limit).unwrap_or(0);
            if let Err(error) = rule::validate_replay_request(after_cursor, limit) {
                return invalid_argument(id, "event.replay", &correlation_id, &format!("{error}"));
            }
            // Server-side clamp: `min(limit, 50)`, never the contract's 1000.
            match node.events.replay(after_cursor, limit) {
                Ok(page) => {
                    log(&attempt_log_line(
                        "event.replay",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, page)
                }
                Err(code) => {
                    log(&attempt_log_line(
                        "event.replay",
                        "error",
                        code,
                        &correlation_id,
                    ));
                    error_envelope(
                        id,
                        code,
                        "the event store is not readable right now",
                        true,
                        Some(&correlation_id),
                    )
                }
            }
        }
        // TASK-I1.1-013: the three discovery methods declared in
        // contracts/commands.yaml (agentClient.list at :9-13, cli.list at
        // :89-93, cli.scan at :94-98). Every arm validates strictly: a field
        // that is not declared in the request `$defs` is rejected, never
        // ignored.
        "cli.scan" => {
            let params = params.as_object().expect("checked");
            if let Some(extra) = params
                .keys()
                .find(|key| !["mode", "include_paths", "idempotency_key"].contains(&key.as_str()))
            {
                return invalid_argument(
                    id,
                    "cli.scan",
                    &correlation_id,
                    &format!("CliScanRequest has an undeclared field: {extra}"),
                );
            }
            let Some(mode) = params.get("mode").and_then(Value::as_str) else {
                return invalid_argument(
                    id,
                    "cli.scan",
                    &correlation_id,
                    "cli.scan requires mode (incremental|full)",
                );
            };
            if !matches!(mode, "incremental" | "full") {
                return invalid_argument(
                    id,
                    "cli.scan",
                    &correlation_id,
                    "mode must be \"incremental\" or \"full\"",
                );
            }
            let Some(idempotency_key) = params
                .get("idempotency_key")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
            else {
                return invalid_argument(
                    id,
                    "cli.scan",
                    &correlation_id,
                    "cli.scan requires a non-empty idempotency_key",
                );
            };
            let mut include_paths: Vec<String> = Vec::new();
            if let Some(value) = params.get("include_paths") {
                let Some(items) = value.as_array() else {
                    return invalid_argument(
                        id,
                        "cli.scan",
                        &correlation_id,
                        "include_paths must be an array of strings",
                    );
                };
                if items.len() > rule_scan::MAX_EXTRA_ROOTS {
                    return invalid_argument(
                        id,
                        "cli.scan",
                        &correlation_id,
                        "include_paths accepts at most 8 roots",
                    );
                }
                for item in items {
                    let Some(path) = item.as_str() else {
                        return invalid_argument(
                            id,
                            "cli.scan",
                            &correlation_id,
                            "include_paths must be an array of strings",
                        );
                    };
                    include_paths.push(path.to_string());
                }
            }
            match node
                .discovery
                .scan(&correlation_id, mode, &include_paths, idempotency_key)
            {
                Ok(result) => {
                    log(&attempt_log_line("cli.scan", "ok", "OK", &correlation_id));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "cli.scan",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "cli.list" => {
            let params = params.as_object().expect("checked");
            if let Some(extra) = params
                .keys()
                .find(|key| !["health_state", "enabled_only"].contains(&key.as_str()))
            {
                return invalid_argument(
                    id,
                    "cli.list",
                    &correlation_id,
                    &format!("CliListRequest has an undeclared field: {extra}"),
                );
            }
            let health_state = match params.get("health_state") {
                None => None,
                Some(value) => {
                    let Some(state) = value.as_str() else {
                        return invalid_argument(
                            id,
                            "cli.list",
                            &correlation_id,
                            "health_state must be a string",
                        );
                    };
                    if !matches!(state, "unknown" | "healthy" | "degraded" | "unhealthy") {
                        return invalid_argument(
                            id,
                            "cli.list",
                            &correlation_id,
                            "health_state is not one of unknown|healthy|degraded|unhealthy",
                        );
                    }
                    Some(state)
                }
            };
            let enabled_only = match params.get("enabled_only") {
                None => false,
                Some(value) => match value.as_bool() {
                    Some(flag) => flag,
                    None => {
                        return invalid_argument(
                            id,
                            "cli.list",
                            &correlation_id,
                            "enabled_only must be a boolean",
                        )
                    }
                },
            };
            match node
                .discovery
                .list_cli(&correlation_id, health_state, enabled_only)
            {
                Ok(result) => {
                    log(&attempt_log_line("cli.list", "ok", "OK", &correlation_id));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "cli.list",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "agentClient.list" => {
            let params = params.as_object().expect("checked");
            if let Some(extra) = params.keys().find(|key| {
                !["resource_kind", "adapter_state", "include_missing", "limit"]
                    .contains(&key.as_str())
            }) {
                return invalid_argument(
                    id,
                    "agentClient.list",
                    &correlation_id,
                    &format!("AgentClientListRequest has an undeclared field: {extra}"),
                );
            }
            let resource_kind = match params.get("resource_kind") {
                None => None,
                Some(value) => {
                    let Some(kind) = value.as_str() else {
                        return invalid_argument(
                            id,
                            "agentClient.list",
                            &correlation_id,
                            "resource_kind must be a string",
                        );
                    };
                    if !matches!(
                        kind,
                        "desktop_app" | "ide_extension" | "local_endpoint" | "developer_tool"
                    ) {
                        return invalid_argument(
                            id,
                            "agentClient.list",
                            &correlation_id,
                            "resource_kind is not one of desktop_app|ide_extension|local_endpoint|developer_tool",
                        );
                    }
                    Some(kind)
                }
            };
            let adapter_state = match params.get("adapter_state") {
                None => None,
                Some(value) => {
                    let Some(state) = value.as_str() else {
                        return invalid_argument(
                            id,
                            "agentClient.list",
                            &correlation_id,
                            "adapter_state must be a string",
                        );
                    };
                    if !matches!(
                        state,
                        "unsupported" | "pending_validation" | "available" | "error"
                    ) {
                        return invalid_argument(
                            id,
                            "agentClient.list",
                            &correlation_id,
                            "adapter_state is not one of unsupported|pending_validation|available|error",
                        );
                    }
                    Some(state)
                }
            };
            let include_missing = match params.get("include_missing") {
                None => false,
                Some(value) => match value.as_bool() {
                    Some(flag) => flag,
                    None => {
                        return invalid_argument(
                            id,
                            "agentClient.list",
                            &correlation_id,
                            "include_missing must be a boolean",
                        )
                    }
                },
            };
            let limit = match params.get("limit") {
                None => None,
                Some(value) => match value.as_i64() {
                    Some(limit) if (1..=500).contains(&limit) => Some(limit),
                    _ => {
                        return invalid_argument(
                            id,
                            "agentClient.list",
                            &correlation_id,
                            "limit must be an integer in 1..=500",
                        )
                    }
                },
            };
            match node.discovery.list_agents(
                &correlation_id,
                resource_kind,
                adapter_state,
                include_missing,
                limit,
            ) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "agentClient.list",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "agentClient.list",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        // M0 D5: the two work item commands declared in contracts/commands.yaml
        // 1.7.0 (:509-513 create, :524-528 list). The runtime owns strict param
        // validation, idempotency and the event; this arm only logs + encodes.
        "workItem.create" => match node.work_items.create(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workItem.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workItem.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workItem.list" => match node.work_items.list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workItem.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workItem.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // M0 D8: workItem.setStatus (additive, contract 1.7.0) — board state
        // switch with idempotency and the work_item.status.changed event.
        "workItem.setStatus" => match node.work_items.set_status(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workItem.setStatus",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workItem.setStatus",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // M2 D1: role library (additive contract 1.7.0 role.* commands). The
        // asset runtime owns strict params, idempotency, events and rows; these
        // arms only log + encode, mirroring the work item arms above.
        "role.create" => match node.assets.create(AssetKind::Role, &correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "role.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "role.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "role.list" => match node.assets.list(AssetKind::Role, &correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line("role.list", "ok", "OK", &correlation_id));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "role.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "role.get" => match node.assets.get(AssetKind::Role, &correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line("role.get", "ok", "OK", &correlation_id));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "role.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "role.publish" => match node
            .assets
            .publish(AssetKind::Role, &correlation_id, params)
        {
            Ok(result) => {
                log(&attempt_log_line(
                    "role.publish",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "role.publish",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "role.updateDraft" => match node.assets.update_role_draft(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "role.updateDraft",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "role.updateDraft",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // M2 D2: team library (team.*) reuses the asset runtime with the
        // frozen team tables; employee library (employee.*) uses its own
        // runtime over employee_profiles / employee_role_qualifications.
        "team.create" => match node.assets.create(AssetKind::Team, &correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "team.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "team.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "team.list" => match node.assets.list(AssetKind::Team, &correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line("team.list", "ok", "OK", &correlation_id));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "team.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "team.get" => match node.assets.get(AssetKind::Team, &correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line("team.get", "ok", "OK", &correlation_id));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "team.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "team.publish" => match node
            .assets
            .publish(AssetKind::Team, &correlation_id, params)
        {
            Ok(result) => {
                log(&attempt_log_line(
                    "team.publish",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "team.publish",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // S4-I (contract 1.10.0, additive): remove one member from a draft team
        // version without touching the employee or the built-in job templates.
        "team.removeMember" => match node.assets.remove_member(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "team.removeMember",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "team.removeMember",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "employee.create" => match node.employees.create(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "employee.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "employee.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "employee.list" => match node.employees.list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "employee.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "employee.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "employee.get" => match node.employees.get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "employee.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "employee.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "employee.disable" => match node.employees.disable(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "employee.disable",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "employee.disable",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // M2 D3: workflow library (workflow.*) reuses the asset runtime with
        // the frozen workflow tables; validate is a read-only structural check
        // over the persisted nodes/edges.
        "workflow.create" => match node
            .assets
            .create(AssetKind::Workflow, &correlation_id, params)
        {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflow.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflow.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workflow.list" => match node
            .assets
            .list(AssetKind::Workflow, &correlation_id, params)
        {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflow.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflow.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workflow.get" => match node
            .assets
            .get(AssetKind::Workflow, &correlation_id, params)
        {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflow.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflow.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workflow.publish" => {
            match node
                .assets
                .publish(AssetKind::Workflow, &correlation_id, params)
            {
                Ok(result) => {
                    log(&attempt_log_line(
                        "workflow.publish",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "workflow.publish",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "workflow.updateDraft" => {
            match node.assets.update_workflow_draft(&correlation_id, params) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "workflow.updateDraft",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "workflow.updateDraft",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "workflow.deprecate" => match node.assets.deprecate_workflow(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflow.deprecate",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflow.deprecate",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "builtinWorkflow.list" => match node.builtin_workflows.list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "builtinWorkflow.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "builtinWorkflow.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "builtinWorkflow.adopt" => match node.builtin_workflows.adopt(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "builtinWorkflow.adopt",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "builtinWorkflow.adopt",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workflow.validate" => match node.assets.validate_workflow(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflow.validate",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflow.validate",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // M2 D4: iteration + development task claim runtime (additive
        // contract 1.7.0 iteration.* / developmentTask.* commands). The runtime
        // owns strict params, idempotency, state machines and declared events.
        "iteration.create" => match node.tasks.iteration_create(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "iteration.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "iteration.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "iteration.list" => match node.tasks.iteration_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "iteration.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "iteration.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "iteration.get" => match node.tasks.iteration_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "iteration.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "iteration.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "iteration.transition" => match node.tasks.iteration_transition(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "iteration.transition",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "iteration.transition",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "developmentTask.createBatch" => {
            match node.tasks.task_create_batch(&correlation_id, params) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "developmentTask.createBatch",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "developmentTask.createBatch",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "developmentTask.list" => match node.tasks.task_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "developmentTask.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "developmentTask.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "developmentTask.get" => match node.tasks.task_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "developmentTask.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "developmentTask.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "developmentTask.claim" => match node.tasks.task_claim(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "developmentTask.claim",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "developmentTask.claim",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "developmentTask.transition" => match node.tasks.task_transition(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "developmentTask.transition",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "developmentTask.transition",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "developmentTask.releaseClaim" => {
            match node.tasks.task_release_claim(&correlation_id, params) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "developmentTask.releaseClaim",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "developmentTask.releaseClaim",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        "repository.add" => match node.workspaces.repository_add(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "repository.add",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "repository.add",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "repository.list" => match node.workspaces.repository_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "repository.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "repository.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "repository.get" => match node.workspaces.repository_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "repository.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "repository.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workspace.create" => match node.workspaces.workspace_create(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workspace.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workspace.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workspace.list" => match node.workspaces.workspace_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workspace.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workspace.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workspace.get" => match node.workspaces.workspace_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workspace.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workspace.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workspace.capture" => match node.workspaces.workspace_capture(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workspace.capture",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workspace.capture",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workspace.remove" => match node.workspaces.workspace_remove(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workspace.remove",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workspace.remove",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "artifact.register" => match node.artifacts.artifact_register(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "artifact.register",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "artifact.register",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "artifact.list" => match node.artifacts.artifact_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "artifact.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "artifact.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "artifact.get" => match node.artifacts.artifact_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "artifact.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "artifact.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "artifact.open" => match node.artifacts.artifact_open(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "artifact.open",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "artifact.open",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "handoff.list" => match node.artifacts.handoff_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "handoff.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "handoff.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "handoff.get" => match node.artifacts.handoff_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "handoff.get",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "handoff.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "handoff.accept" => match node.artifacts.handoff_accept(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "handoff.accept",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "handoff.accept",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "handoff.consume" => match node.artifacts.handoff_consume(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "handoff.consume",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "handoff.consume",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "defect.create" => match node.defects.defect_create(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "defect.create",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "defect.create",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "defect.get" => match node.defects.defect_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line("defect.get", "ok", "OK", &correlation_id));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "defect.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "defect.list" => match node.defects.defect_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "defect.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "defect.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "defect.triage" => match node.defects.defect_triage(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "defect.triage",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "defect.triage",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "rework.createCycle" => match node.defects.rework_create_cycle(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "rework.createCycle",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "rework.createCycle",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "rework.get" => match node.defects.rework_get(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line("rework.get", "ok", "OK", &correlation_id));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "rework.get",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "rework.list" => match node.defects.rework_list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "rework.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "rework.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "rework.transition" => match node.defects.rework_transition(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "rework.transition",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "rework.transition",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // V2.0: one-line launch plan creation and four-gate validation.
        "execution.createPlan" => match node.v2_launch.create_plan(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "execution.createPlan",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "execution.createPlan",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "execution.validatePlan" => match node.v2_launch.validate_plan(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "execution.validatePlan",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "execution.validatePlan",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // V2.0 submit gate: execution.createRun re-runs the four gates and
        // only creates a WorkflowRun when every gate is green.
        "execution.createRun" => match node.v2_launch.create_run(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "execution.createRun",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "execution.createRun",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // V2.0 withdraw: workflowRun.cancel enforces the 10 s window, flips the
        // Run to cancelled and returns the plan to draft.
        "workflowRun.cancel" => match node.v2_launch.cancel_run(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflowRun.cancel",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflowRun.cancel",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // M0 D6: execution.dispatchPrompt (additive) plus the two already
        // declared read commands workflowRun.list / executionLog.list. The
        // runtime owns strict params, idempotency, the ACP call and persistence;
        // this arm only logs + encodes.
        "execution.dispatchPrompt" => match node.dispatch.dispatch(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "execution.dispatchPrompt",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "execution.dispatchPrompt",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "workflowRun.list" => match node.dispatch.list_runs(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflowRun.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflowRun.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        "executionLog.list" => match node.dispatch.list_log(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "executionLog.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "executionLog.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // S3-I: adopt one built-in job into a draft team version in one tx.
        "builtinJob.adopt" => match node.builtin_jobs.adopt(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "builtinJob.adopt",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "builtinJob.adopt",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // S4-I (contract 1.10.0, additive): read-only built-in job catalog.
        "builtinJob.list" => match node.builtin_jobs.list(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "builtinJob.list",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "builtinJob.list",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // F3 (contract 1.11.0, additive): bind a work item revision to a
        // published workflow + team version with full snapshots.
        "workItem.bindRevisions" => {
            match node.f3_capabilities.bind_revisions(&correlation_id, params) {
                Ok(result) => {
                    log(&attempt_log_line(
                        "workItem.bindRevisions",
                        "ok",
                        "OK",
                        &correlation_id,
                    ));
                    success_envelope(id, result)
                }
                Err(error) => {
                    log(&attempt_log_line(
                        "workItem.bindRevisions",
                        "error",
                        &error.code,
                        &correlation_id,
                    ));
                    db_error_envelope(id, &error)
                }
            }
        }
        // F3: assign a role version to a draft workflow node before publish.
        "workflow.setNodeRole" => match node.f3_capabilities.set_node_role(&correlation_id, params)
        {
            Ok(result) => {
                log(&attempt_log_line(
                    "workflow.setNodeRole",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "workflow.setNodeRole",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        // F3: manually register a local CLI executable for dispatch.
        "cli.register" => match node.f3_capabilities.register_cli(&correlation_id, params) {
            Ok(result) => {
                log(&attempt_log_line(
                    "cli.register",
                    "ok",
                    "OK",
                    &correlation_id,
                ));
                success_envelope(id, result)
            }
            Err(error) => {
                log(&attempt_log_line(
                    "cli.register",
                    "error",
                    &error.code,
                    &correlation_id,
                ));
                db_error_envelope(id, &error)
            }
        },
        other => error_envelope(
            id,
            "IPC_UNKNOWN_METHOD",
            &format!("method is not declared in contracts/commands.yaml: {other}"),
            false,
            Some(&correlation_id),
        ),
    }
}

fn publish_record(dir: &Path, record: DaemonRuntime) {
    let _ = write_runtime_atomic(dir, &record);
}

// The transport token comparison moved to `maestro-ipc::auth::constant_time_eq`
// (TASK-I1.1-004): one implementation, imported above, same truth table.

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    fn node(dir: PathBuf) -> NodeRef {
        NodeRef {
            instance_id: "inst-1".to_string(),
            token: "t0ken-value".to_string(),
            pid: 42,
            parent_pid: 7,
            session_id: "sess".to_string(),
            port: 51_234,
            started_at: "2026-12-08T00:00:00Z".to_string(),
            started_at_ms: now_ms(),
            db: Arc::new(DbRuntime::new(dir.join("db-root"))),
            events: Arc::new(EventStoreRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            discovery: Arc::new(DiscoveryRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            work_items: Arc::new(WorkItemRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            dispatch: Arc::new(DispatchRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            assets: Arc::new(AssetRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            employees: Arc::new(EmployeeRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            builtin_jobs: Arc::new(BuiltinJobsRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            builtin_workflows: Arc::new(BuiltinWorkflowsRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            f3_capabilities: Arc::new(F3Runtime::new(dir.join("db-root").join("maestro.db"))),
            tasks: Arc::new(TaskRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            workspaces: Arc::new(WorkspaceRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            artifacts: Arc::new(ArtifactRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            defects: Arc::new(DefectRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            v2_launch: Arc::new(V2LaunchRuntime::new(
                dir.join("db-root").join("maestro.db"),
                "inst-1".to_string(),
            )),
            runtime_dir: dir,
        }
    }

    fn frame(auth: &str, method: &str, id: &str, params: Value) -> String {
        json!({
            "auth": auth,
            "request": {"jsonrpc": "2.0", "id": id, "method": method, "params": params},
        })
        .to_string()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("maestro-015-daemon-{tag}-{}", now_ms()))
    }

    #[test]
    fn tc105_status_round_trip_reports_the_real_process_identity() {
        let dir = temp_dir("status");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let response = dispatch(
            &frame("t0ken-value", "system.getStatus", "cid-00000001", json!({})),
            &node(dir.clone()),
            &shared,
        );
        assert_eq!(response["jsonrpc"], "2.0");
        assert_eq!(response["id"], "cid-00000001");
        assert_eq!(response["result"]["daemon_state"], "RUNNING");
        assert_eq!(response["result"]["pid"], 42);
        assert_eq!(response["result"]["parent_pid"], 7);
        assert_eq!(response["result"]["instance_id"], "inst-1");
        assert_eq!(response["result"]["reason"], "ok");
        assert!(response["result"]["uptime_ms"].is_u64());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc105_response_envelope_travels_inside_the_transport_shell() {
        // Regression guard for the real-loopback gap: a bare JSON-RPC response
        // is invisible to the strict client shell parser, so a healthy daemon
        // was being reported as DISCONNECTED/probe_protocol_error.
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
        let port = listener.local_addr().expect("local addr").port();
        let dir = temp_dir("shell");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let node = node(dir.clone());
        let server = thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                serve(stream, &node, &shared);
            }
        });

        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect daemon");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set read timeout");
        let request = frame(
            "t0ken-value",
            "system.getStatus",
            "cid-shell-0001",
            json!({}),
        );
        stream
            .write_all(format!("{request}\n").as_bytes())
            .expect("write frame");
        let mut line = String::new();
        BufReader::new(stream)
            .read_line(&mut line)
            .expect("read response shell");

        let shell: Value = serde_json::from_str(line.trim()).expect("response is JSON");
        assert_eq!(shell["auth"], "t0ken-value");
        assert_eq!(shell["response"]["jsonrpc"], "2.0");
        assert_eq!(shell["response"]["id"], "cid-shell-0001");
        assert_eq!(shell["response"]["result"]["daemon_state"], "RUNNING");
        assert!(
            shell.get("result").is_none(),
            "the contract envelope must stay inside the transport shell"
        );
        server.join().expect("daemon serve thread");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc105_unauthorized_reply_does_not_leak_the_token_through_the_shell() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
        let port = listener.local_addr().expect("local addr").port();
        let dir = temp_dir("shell-secret");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let node = node(dir.clone());
        let server = thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                serve(stream, &node, &shared);
            }
        });

        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect daemon");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set read timeout");
        let request = frame(
            "wrong-token",
            "system.getStatus",
            "cid-shell-0002",
            json!({}),
        );
        stream
            .write_all(format!("{request}\n").as_bytes())
            .expect("write frame");
        let mut line = String::new();
        BufReader::new(stream)
            .read_line(&mut line)
            .expect("read rejection shell");

        assert!(
            !line.contains("t0ken-value"),
            "a rejected peer must not learn the real token"
        );
        let shell: Value = serde_json::from_str(line.trim()).expect("rejection is JSON");
        assert!(
            shell.get("auth").is_none(),
            "error shells carry no auth echo"
        );
        assert_eq!(shell["response"]["error"]["code"], "IPC_UNAUTHORIZED");
        server.join().expect("daemon serve thread");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc105_unknown_method_and_wrong_token_fail_closed() {
        let dir = temp_dir("fail");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let unknown = dispatch(
            // TASK-I1.1-013: `agentClient.list` is now implemented, so the
            // "unknown method" fixture moves to `event.subscribe`, which stays
            // declared but unimplemented. Equivalent replacement, not a
            // weakening: the assertion still requires a fail-closed rejection.
            &frame("t0ken-value", "event.subscribe", "cid-00000002", json!({})),
            &node(dir.clone()),
            &shared,
        );
        assert_eq!(unknown["error"]["code"], "IPC_UNKNOWN_METHOD");
        assert_eq!(unknown["error"]["retryable"], false);

        let unauthorised = dispatch(
            &frame("wrong", "system.getStatus", "cid-00000003", json!({})),
            &node(dir.clone()),
            &shared,
        );
        assert_eq!(unauthorised["error"]["code"], "IPC_UNAUTHORIZED");
        // The rejection must never echo the real token.
        assert!(!unauthorised.to_string().contains("t0ken-value"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc106_shutdown_is_idempotent_per_key_and_requires_the_key() {
        let dir = temp_dir("shutdown");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let node = node(dir.clone());

        let missing = dispatch(
            &frame(
                "t0ken-value",
                "system.shutdown",
                "cid-00000004",
                json!({"mode": "graceful"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(missing["error"]["code"], "IPC_INVALID_ARGUMENT");

        let bad_mode = dispatch(
            &frame(
                "t0ken-value",
                "system.shutdown",
                "cid-00000005",
                json!({"mode": "immediately", "idempotency_key": "k-1"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(bad_mode["error"]["code"], "IPC_INVALID_ARGUMENT");

        let first = dispatch(
            &frame(
                "t0ken-value",
                "system.shutdown",
                "cid-00000006",
                json!({"mode": "graceful", "idempotency_key": "k-1"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(first["result"]["state"], "STOPPED");

        // Same key: same answer, no second stop side effect.
        let second = dispatch(
            &frame(
                "t0ken-value",
                "system.shutdown",
                "cid-00000007",
                json!({"mode": "graceful", "idempotency_key": "k-1"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(second["result"]["state"], "SHUTDOWN_ACCEPTED");
        let record = crate::runtime::read_runtime(&dir).expect("stopped runtime file");
        assert!(record.stopped);
        assert_eq!(record.last_idempotency_key.as_deref(), Some("k-1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc109_empty_params_are_enforced_for_get_status() {
        let dir = temp_dir("params");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let response = dispatch(
            &frame(
                "t0ken-value",
                "system.getStatus",
                "cid-00000008",
                json!({"correlation_id": "cid-00000008"}),
            ),
            &node(dir.clone()),
            &shared,
        );
        assert_eq!(response["error"]["code"], "IPC_INVALID_ARGUMENT");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc109_undeclared_envelope_fields_and_bad_ids_fail_closed() {
        let dir = temp_dir("envelope");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let extra = json!({
            "auth": "t0ken-value",
            "request": {
                "jsonrpc": "2.0",
                "id": "cid-00000009",
                "method": "system.getStatus",
                "params": {},
                "token": "leak",
            },
        })
        .to_string();
        assert_eq!(
            dispatch(&extra, &node(dir.clone()), &shared)["error"]["code"],
            "IPC_INVALID_FRAME"
        );
        assert_eq!(
            dispatch(
                &frame("t0ken-value", "system.getStatus", "short", json!({})),
                &node(dir.clone()),
                &shared
            )["error"]["code"],
            "IPC_INVALID_ARGUMENT"
        );
        assert_eq!(
            dispatch("not json", &node(dir.clone()), &shared)["error"]["code"],
            "IPC_INVALID_FRAME"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc109_transport_token_comparison_is_exact() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "ab"));
        assert!(!constant_time_eq("", "abc"));
    }

    #[test]
    fn tc043_db_dispatch_rejects_undeclared_fields_and_missing_confirm() {
        let dir = temp_dir("db-params");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let node = node(dir.clone());

        // A field outside the contract must be rejected, not ignored: that is
        // how a client is stopped from smuggling a path or SQL into the daemon.
        let extra = dispatch(
            &frame(
                "t0ken-value",
                "db.migrate",
                "cid-00000010",
                json!({
                    "idempotency_key": "k-1",
                    "failure_injection": "none",
                    "database_path": "C:\\tampered.db",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(extra["error"]["code"], "IPC_INVALID_ARGUMENT");
        assert_eq!(extra["error"]["retryable"], false);

        let missing_injection = dispatch(
            &frame(
                "t0ken-value",
                "db.migrate",
                "cid-00000011",
                json!({"idempotency_key": "k-1"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(missing_injection["error"]["code"], "IPC_INVALID_ARGUMENT");

        // Restore without an explicit second confirmation is refused server side.
        for (tag, params) in [
            (
                "missing",
                json!({
                    "idempotency_key": "r-1",
                    "backup_id": "b1",
                    "expected_version": "1.4.0",
                }),
            ),
            (
                "false",
                json!({
                    "idempotency_key": "r-1",
                    "backup_id": "b1",
                    "expected_version": "1.4.0",
                    "confirm": false,
                }),
            ),
        ] {
            let response = dispatch(
                &frame(
                    "t0ken-value",
                    "db.restore",
                    &format!("cid-db-restore-{tag}"),
                    params,
                ),
                &node,
                &shared,
            );
            assert_eq!(
                response["error"]["code"], "IPC_INVALID_ARGUMENT",
                "restore {tag} confirmation must be refused"
            );
            assert_eq!(response["error"]["retryable"], false);
        }

        let extra_restore = dispatch(
            &frame(
                "t0ken-value",
                "db.restore",
                "cid-00000012",
                json!({
                    "idempotency_key": "r-1",
                    "backup_id": "b1",
                    "expected_version": "1.4.0",
                    "confirm": true,
                    "source_path": "C:\\evil.db",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(extra_restore["error"]["code"], "IPC_INVALID_ARGUMENT");

        let get_status_with_params = dispatch(
            &frame(
                "t0ken-value",
                "db.getStatus",
                "cid-00000013",
                json!({"correlation_id": "cid-00000013"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(
            get_status_with_params["error"]["code"],
            "IPC_INVALID_ARGUMENT"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc109_db_get_status_is_probe_derived_not_a_constant() {
        let dir = temp_dir("db-status");
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let node = node(dir.clone());
        let response = dispatch(
            &frame("t0ken-value", "db.getStatus", "cid-db-status-01", json!({})),
            &node,
            &shared,
        );
        assert_eq!(response["result"]["db_state"], "NOT_INITIALIZED");
        assert_eq!(response["result"]["latest_schema_version"], "1.8.0");
        assert_eq!(response["result"]["backup_count"], 0);
        assert_eq!(response["result"]["correlation_id"], "cid-db-status-01");
        assert_eq!(response["result"]["idempotency_scope"], "session_only");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // TASK-I1.1-010 / TC-038: Attempt lines carry the UI cid plus a distinct
    // causation token; stable codes only, never request values or credentials.
    #[test]
    fn tc038_attempt_line_reconciles_with_the_request_cid() {
        let cid = "cid-010-attempt-00000001";
        let line = attempt_log_line("db.migrate", "error", "DB_MIGRATION_FAILED", cid);
        assert!(line.contains("attempt=db.migrate"));
        assert!(line.contains("outcome=error"));
        assert!(line.contains("code=DB_MIGRATION_FAILED"));
        assert!(line.contains(&format!("correlation_id={cid}")));
        assert!(line.contains("causation_id=cause-attempt-"));
        assert!(line.contains("log_schema=maestro.log/1.6.0"));
        assert!(
            !line.contains("broken_initial"),
            "injection value must not be logged"
        );
    }

    #[test]
    fn tc038_secret_scan_of_log_and_attempt_lines_has_zero_hits() {
        let token = "DAEMON-TOKEN-VALUE-010";
        let line = format!(
            "{} token={token} secret=\"{token}\" password: bearer {token}",
            attempt_log_line("db.restore", "ok", "RESTORED", "cid-010-secret-0000001")
        );
        let sanitized = sanitize_log_line(&line);
        assert!(
            !sanitized.contains(token),
            "secret scan must find zero credential hits"
        );
        assert!(sanitized.contains("[REDACTED]"));
        assert!(sanitized.contains("correlation_id=cid-010-secret-0000001"));
        assert!(!sanitized.contains('\n'));
    }

    #[test]
    fn tc038_failure_boundary_and_recovery_attempt_lines_keep_fresh_causation() {
        let bad = attempt_log_line("db.backup", "error", "DAEMON_UNAVAILABLE", "short");
        assert!(bad.contains("causation_id=cause-attempt-unavailable"));
        let exact = "cid-0000";
        assert_eq!(exact.len(), 8);
        assert!(attempt_log_line("db.backup", "ok", "BACKED_UP", exact)
            .contains("causation_id=cause-attempt-"));
        let recovered =
            attempt_log_line("db.backup", "ok", "BACKED_UP", "cid-010-recovery-0000001");
        assert_ne!(bad, recovered);
        assert!(recovered.contains("correlation_id=cid-010-recovery-0000001"));
    }

    // ------------------------------------------------------------------
    // TASK-I1.1-006: event store, cursor and outbox at the daemon boundary.
    // ------------------------------------------------------------------

    /// A node whose main database was really migrated, so the `events` /
    /// `outbox` tables exist. Nothing here fabricates a schema.
    fn migrated_node(dir: PathBuf) -> NodeRef {
        let node = node(dir);
        node.db
            .migrate("cid-006-migrate-0001", "op-key-006-0001", "none")
            .expect("the main database must migrate for the event store to exist");
        node
    }

    // M0 D5: workItem.create/list through the real dispatch path — strict
    // params, idempotency, real SQLite rows and the work_item.created event.
    fn m0_work_item_create(node: &NodeRef, shared: &Shared, id: &str, key: &str) -> Value {
        dispatch(
            &frame(
                "t0ken-value",
                "workItem.create",
                id,
                json!({
                    "project_id": "project-m0",
                    "title": "D5 real client item",
                    "description": "created through the real daemon dispatch",
                    "priority": "normal",
                    "idempotency_key": key,
                }),
            ),
            node,
            shared,
        )
    }

    // M2 D1: role.create/list/publish through the real daemon dispatch path —
    // strict params, idempotency, real SQLite rows and asset.version.published.
    fn m2_role_create(node: &NodeRef, shared: &Shared, id: &str, key: &str, name: &str) -> Value {
        dispatch(
            &frame(
                "t0ken-value",
                "role.create",
                id,
                json!({
                    "name": name,
                    "responsibility": "review code",
                    "skills": ["rust"],
                    "idempotency_key": key,
                }),
            ),
            node,
            shared,
        )
    }

    #[test]
    fn m2_d1_role_create_list_publish_and_idempotent_replay() {
        let dir = temp_dir("m2-role-d1");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let before = dispatch(
            &frame("t0ken-value", "role.list", "cid-m2-list-0", json!({})),
            &node,
            &shared,
        );
        // db.migrate seeds the 10 built-in jobs before any user role exists.
        assert_eq!(before["result"]["items"].as_array().map(Vec::len), Some(10));

        let created = m2_role_create(
            &node,
            &shared,
            "cid-m2-create-1",
            "m2-role-key-1",
            "Reviewer",
        );
        assert_eq!(created["result"]["status"], "draft");
        let role_id = created["result"]["asset_id"].as_str().unwrap().to_string();
        let version_id = created["result"]["version_id"]
            .as_str()
            .unwrap()
            .to_string();

        // Same key replay is side-effect free and byte-identical.
        let replay = m2_role_create(
            &node,
            &shared,
            "cid-m2-replay-1",
            "m2-role-key-1",
            "Reviewer",
        );
        assert_eq!(replay["result"], created["result"]);

        let listed = dispatch(
            &frame("t0ken-value", "role.list", "cid-m2-list-1", json!({})),
            &node,
            &shared,
        );
        assert_eq!(listed["result"]["items"].as_array().map(Vec::len), Some(11));

        let published = dispatch(
            &frame(
                "t0ken-value",
                "role.publish",
                "cid-m2-pub-1",
                json!({
                    "asset_id": role_id,
                    "draft_version_id": version_id,
                    "idempotency_key": "m2-pub-key-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(published["result"]["status"], "published");

        let got = dispatch(
            &frame(
                "t0ken-value",
                "role.get",
                "cid-m2-get-1",
                json!({"id": role_id}),
            ),
            &node,
            &shared,
        );
        assert_eq!(got["result"]["status"], "published");

        // The frozen asset.version.published event was really appended.
        let events = dispatch(
            &frame(
                "t0ken-value",
                "event.replay",
                "cid-m2-ev-1",
                json!({"after_cursor": 0, "limit": 100}),
            ),
            &node,
            &shared,
        );
        let event_types: Vec<&str> = events["result"]["events"]
            .as_array()
            .map(|array| {
                array
                    .iter()
                    .filter_map(|event| event["event_type"].as_str())
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            event_types.contains(&"asset.version.published"),
            "publish event must be present, got {event_types:?}"
        );
    }

    #[test]
    fn i2_t01_role_update_draft_through_dispatch() {
        let dir = temp_dir("i2-t01-role-update-draft");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let created = m2_role_create(
            &node,
            &shared,
            "cid-i2t01-create",
            "i2t01-role-key",
            "Reviewer",
        );
        let role_id = created["result"]["asset_id"].as_str().unwrap().to_string();
        let v1 = created["result"]["version_id"]
            .as_str()
            .unwrap()
            .to_string();
        let published = dispatch(
            &frame(
                "t0ken-value",
                "role.publish",
                "cid-i2t01-pub",
                json!({
                    "asset_id": role_id,
                    "draft_version_id": v1,
                    "idempotency_key": "i2t01-pub-key",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(published["result"]["status"], "published");

        let params = json!({
            "role_id": role_id,
            "expected_version": 1,
            "draft": {"name": "Reviewer", "responsibility": "review Rust PRs"},
            "idempotency_key": "i2t01-update-key",
        });
        let updated = dispatch(
            &frame(
                "t0ken-value",
                "role.updateDraft",
                "cid-i2t01-update",
                params.clone(),
            ),
            &node,
            &shared,
        );
        assert_eq!(updated["result"]["status"], "draft");
        assert_eq!(updated["result"]["version"], 2);
        let replay = dispatch(
            &frame(
                "t0ken-value",
                "role.updateDraft",
                "cid-i2t01-replay",
                params,
            ),
            &node,
            &shared,
        );
        assert_eq!(replay["result"], updated["result"]);
        let got = dispatch(
            &frame(
                "t0ken-value",
                "role.get",
                "cid-i2t01-get",
                json!({"id": role_id}),
            ),
            &node,
            &shared,
        );
        assert_eq!(got["result"]["status"], "published");
        assert_eq!(got["result"]["version_id"], v1);
    }

    // M2 D2: team + employee libraries through the real daemon dispatch path.
    #[test]
    fn m2_d2_employee_and_team_through_dispatch() {
        let dir = temp_dir("m2-d2");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let role = m2_role_create(&node, &shared, "cid-m2-role-d2", "m2-role-d2", "Engineer");
        let role_id = role["result"]["asset_id"].as_str().unwrap().to_string();

        let emp = dispatch(
            &frame(
                "t0ken-value",
                "employee.create",
                "cid-m2-emp-1",
                json!({
                    "display_name": "Ada",
                    "skill_tags": ["rust"],
                    "role_ids": [role_id],
                    "idempotency_key": "m2-emp-key-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(emp["result"]["status"], "active");
        assert_eq!(emp["result"]["role_ids"][0], role_id);
        let employee_id = emp["result"]["employee_id"].as_str().unwrap().to_string();

        let team = dispatch(
            &frame(
                "t0ken-value",
                "team.create",
                "cid-m2-team-1",
                json!({
                    "name": "Core Team",
                    "members": [{"employee_id": employee_id, "priority": 10}],
                    "idempotency_key": "m2-team-key-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(team["result"]["status"], "draft");
        let team_id = team["result"]["asset_id"].as_str().unwrap().to_string();
        let team_version = team["result"]["version_id"].as_str().unwrap().to_string();

        let listed = dispatch(
            &frame("t0ken-value", "team.list", "cid-m2-team-list", json!({})),
            &node,
            &shared,
        );
        assert_eq!(listed["result"]["items"].as_array().map(Vec::len), Some(1));

        let employees = dispatch(
            &frame("t0ken-value", "employee.list", "cid-m2-emp-list", json!({})),
            &node,
            &shared,
        );
        assert_eq!(
            employees["result"]["items"].as_array().map(Vec::len),
            Some(1)
        );

        let published = dispatch(
            &frame(
                "t0ken-value",
                "team.publish",
                "cid-m2-team-pub",
                json!({
                    "asset_id": team_id,
                    "draft_version_id": team_version,
                    "idempotency_key": "m2-team-pub-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(published["result"]["status"], "published");

        let disabled = dispatch(
            &frame(
                "t0ken-value",
                "employee.disable",
                "cid-m2-emp-dis",
                json!({"id": employee_id, "idempotency_key": "m2-emp-dis-1"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(disabled["result"]["state"], "disabled");
        let after = dispatch(
            &frame(
                "t0ken-value",
                "employee.get",
                "cid-m2-emp-get",
                json!({"id": employee_id}),
            ),
            &node,
            &shared,
        );
        assert_eq!(after["result"]["status"], "disabled");
    }

    // S2-I: built-in workflow catalog + adopt + read-only refusal through the
    // real daemon dispatch path.
    #[test]
    fn s2_i_builtin_workflow_dispatch_roundtrip() {
        let dir = temp_dir("s2i-wf");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let listed = dispatch(
            &frame(
                "t0ken-value",
                "builtinWorkflow.list",
                "cid-s2-list",
                json!({}),
            ),
            &node,
            &shared,
        );
        let items = listed["result"]["items"].as_array().expect("items");
        assert_eq!(items.len(), 4);
        assert_eq!(items[0]["builtin_key"], "a_requirement_driven");

        let adopted = dispatch(
            &frame(
                "t0ken-value",
                "builtinWorkflow.adopt",
                "cid-s2-adopt",
                json!({
                    "builtin_key": "a_requirement_driven",
                    "name": "我的需求流程",
                    "idempotency_key": "s2-adopt-key",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(adopted["result"]["status"], "draft");
        let user_workflow_id = adopted["result"]["workflow_id"]
            .as_str()
            .unwrap()
            .to_string();

        let refused = dispatch(
            &frame(
                "t0ken-value",
                "workflow.updateDraft",
                "cid-s2-refused",
                json!({
                    "workflow_id": "builtin:a_requirement_driven",
                    "expected_version": 1,
                    "draft": {"name": "hacked"},
                    "idempotency_key": "s2-refused-key",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(refused["error"]["code"], "IPC_INVALID_ARGUMENT");
        assert!(refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("built-in workflows are read-only"));

        // The refused key was not occupied: the same key updates the user draft.
        let updated = dispatch(
            &frame(
                "t0ken-value",
                "workflow.updateDraft",
                "cid-s2-update",
                json!({
                    "workflow_id": user_workflow_id,
                    "expected_version": 1,
                    "draft": {"name": "我的需求流程 v2"},
                    "idempotency_key": "s2-refused-key",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(updated["result"]["version"], 2);
        assert_eq!(updated["result"]["status"], "draft");
    }

    // M2 D3: workflow library + validate through the real daemon dispatch path.
    #[test]
    fn m2_d3_workflow_through_dispatch() {
        let dir = temp_dir("m2-d3");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let created = dispatch(
            &frame(
                "t0ken-value",
                "workflow.create",
                "cid-m2-wf-1",
                json!({
                    "name": "Minimal Delivery Flow",
                    "nodes": [
                        {"node_key": "plan", "title": "Plan work", "node_type": "agent_task"},
                        {"node_key": "review", "title": "Review work", "node_type": "human_task"}
                    ],
                    "edges": [{"from_node_key": "plan", "to_node_key": "review"}],
                    "idempotency_key": "m2-wf-key-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(created["result"]["status"], "draft");
        let workflow_id = created["result"]["asset_id"].as_str().unwrap().to_string();
        let version_id = created["result"]["version_id"]
            .as_str()
            .unwrap()
            .to_string();

        let listed = dispatch(
            &frame("t0ken-value", "workflow.list", "cid-m2-wf-list", json!({})),
            &node,
            &shared,
        );
        let listed_items = listed["result"]["items"].as_array().expect("items array");
        assert!(listed_items
            .iter()
            .any(|item| item["asset_id"].as_str() == Some(workflow_id.as_str())));
        assert_eq!(
            listed_items
                .iter()
                .filter(|item| item["asset_id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("builtin:")))
                .count(),
            4,
            "the four seeded built-in workflows stay listed alongside user drafts"
        );

        let validated = dispatch(
            &frame(
                "t0ken-value",
                "workflow.validate",
                "cid-m2-wf-validate",
                json!({"id": workflow_id}),
            ),
            &node,
            &shared,
        );
        assert_eq!(validated["result"]["valid"], true);
        assert_eq!(
            validated["result"]["errors"].as_array().map(Vec::len),
            Some(0)
        );

        let published = dispatch(
            &frame(
                "t0ken-value",
                "workflow.publish",
                "cid-m2-wf-pub",
                json!({
                    "asset_id": workflow_id,
                    "draft_version_id": version_id,
                    "idempotency_key": "m2-wf-pub-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(published["result"]["status"], "published");

        let got = dispatch(
            &frame(
                "t0ken-value",
                "workflow.get",
                "cid-m2-wf-get",
                json!({"id": workflow_id}),
            ),
            &node,
            &shared,
        );
        assert_eq!(got["result"]["status"], "published");
    }

    #[test]
    fn m0_d5_create_writes_real_rows_and_list_reads_them_back_after_reopen() {
        let dir = temp_dir("work-items-d5");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let before = dispatch(
            &frame("t0ken-value", "workItem.list", "cid-d5-list-0", json!({})),
            &node,
            &shared,
        );
        assert_eq!(before["result"]["items"].as_array().map(Vec::len), Some(0));

        let created = m0_work_item_create(&node, &shared, "cid-d5-create-1", "op-d5-create-1");
        assert_eq!(created["result"]["title"], "D5 real client item");
        assert_eq!(created["result"]["status"], "draft");
        assert_eq!(created["result"]["project_id"], "project-m0");
        let work_item_id = created["result"]["work_item_id"]
            .as_str()
            .expect("work_item_id")
            .to_string();
        assert!(work_item_id.starts_with("wi-"));

        // Same key with same body is an idempotent replay, not a second row.
        let replayed = m0_work_item_create(&node, &shared, "cid-d5-create-2", "op-d5-create-1");
        assert_eq!(replayed["result"]["work_item_id"], work_item_id);

        let list = dispatch(
            &frame("t0ken-value", "workItem.list", "cid-d5-list-1", json!({})),
            &node,
            &shared,
        );
        let items = list["result"]["items"].as_array().expect("items");
        assert_eq!(items.len(), 1, "one work item after a create + replay");
        assert_eq!(items[0]["title"], "D5 real client item");
        assert!(list["result"]["next_cursor"].is_null());

        // A work_item.created event was appended for the create.
        let replay_page = replay(
            &node,
            &shared,
            "cid-d5-replay",
            json!({
                "after_cursor": 0, "limit": 100
            }),
        );
        let types: Vec<&str> = replay_page["result"]["events"]
            .as_array()
            .expect("events")
            .iter()
            .filter_map(|event| event["event_type"].as_str())
            .collect();
        assert!(
            types.contains(&"work_item.created"),
            "work_item.created must be appended, got {types:?}"
        );

        // Reopen the same DB through a fresh NodeRef: the row survives.
        let reopened = migrated_node(dir.clone());
        let after = dispatch(
            &frame("t0ken-value", "workItem.list", "cid-d5-list-2", json!({})),
            &reopened,
            &shared,
        );
        let reopened_items = after["result"]["items"].as_array().expect("items");
        assert_eq!(reopened_items.len(), 1, "work item survives close+reopen");
        assert_eq!(reopened_items[0]["work_item_id"], work_item_id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // M0 D8: workItem.setStatus switches the three board states, persists
    // across reopen, replays idempotently and appends work_item.status.changed.
    #[test]
    fn m0_d8_set_status_switches_board_state_persists_and_appends_event() {
        let dir = temp_dir("work-items-d8");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let created = m0_work_item_create(&node, &shared, "cid-d8-create", "op-d8-create");
        let work_item_id = created["result"]["work_item_id"]
            .as_str()
            .expect("work_item_id")
            .to_string();
        assert_eq!(created["result"]["status"], "draft");

        let moved = dispatch(
            &frame(
                "t0ken-value",
                "workItem.setStatus",
                "cid-d8-status-1",
                json!({
                    "work_item_id": work_item_id,
                    "status": "running",
                    "idempotency_key": "op-d8-status-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(moved["result"]["work_item_id"], work_item_id);
        assert_eq!(moved["result"]["status"], "running");
        assert_eq!(moved["result"]["version"], 1);

        // Same key + same body replays the stored result, no second row/event.
        let replayed = dispatch(
            &frame(
                "t0ken-value",
                "workItem.setStatus",
                "cid-d8-status-2",
                json!({
                    "work_item_id": work_item_id,
                    "status": "running",
                    "idempotency_key": "op-d8-status-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(replayed["result"], moved["result"]);

        // Same key with a different body conflicts.
        let conflict = dispatch(
            &frame(
                "t0ken-value",
                "workItem.setStatus",
                "cid-d8-status-3",
                json!({
                    "work_item_id": work_item_id,
                    "status": "accepted",
                    "idempotency_key": "op-d8-status-1",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(conflict["error"]["code"], "IDEMPOTENCY_CONFLICT");

        // A status outside the three board targets is rejected.
        let invalid = dispatch(
            &frame(
                "t0ken-value",
                "workItem.setStatus",
                "cid-d8-status-4",
                json!({
                    "work_item_id": work_item_id,
                    "status": "delivered",
                    "idempotency_key": "op-d8-status-invalid",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(invalid["error"]["code"], "IPC_INVALID_ARGUMENT");

        // A missing work item is rejected, not silently created.
        let missing = dispatch(
            &frame(
                "t0ken-value",
                "workItem.setStatus",
                "cid-d8-status-5",
                json!({
                    "work_item_id": "wi-missing",
                    "status": "accepted",
                    "idempotency_key": "op-d8-status-missing",
                }),
            ),
            &node,
            &shared,
        );
        assert_eq!(missing["error"]["code"], "IPC_INVALID_ARGUMENT");

        // Reopen the same DB through a fresh NodeRef: the switched status survives.
        let reopened = migrated_node(dir.clone());
        let list = dispatch(
            &frame("t0ken-value", "workItem.list", "cid-d8-list", json!({})),
            &reopened,
            &shared,
        );
        let items = list["result"]["items"].as_array().expect("items");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["work_item_id"], work_item_id);
        assert_eq!(items[0]["status"], "running");

        let replay_page = replay(
            &reopened,
            &shared,
            "cid-d8-replay",
            json!({"after_cursor": 0, "limit": 100}),
        );
        let status_events: Vec<&Value> = replay_page["result"]["events"]
            .as_array()
            .expect("events")
            .iter()
            .filter(|event| event["event_type"] == "work_item.status.changed")
            .collect();
        assert_eq!(
            status_events.len(),
            1,
            "exactly one status event for one real change (replay and rejects append none)"
        );
        assert_eq!(status_events[0]["payload"]["previous_status"], "draft");
        assert_eq!(status_events[0]["payload"]["status"], "running");
        assert_eq!(status_events[0]["payload"]["work_item_id"], work_item_id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn status(node: &NodeRef, shared: &Shared, cid: &str) -> Value {
        dispatch(
            &frame("t0ken-value", "system.getStatus", cid, json!({})),
            node,
            shared,
        )
    }

    fn replay(node: &NodeRef, shared: &Shared, cid: &str, params: Value) -> Value {
        dispatch(
            &frame("t0ken-value", "event.replay", cid, params),
            node,
            shared,
        )
    }

    /// TC-041: one bounded, strictly increasing page; every envelope field is
    /// declared; `next_cursor` is the last returned cursor, and a page that
    /// starts after it is empty (no gap, no repeat).
    #[test]
    fn tc041_success_event_replay_pages_the_real_store_without_gaps_or_repeats() {
        let dir = temp_dir("event-replay");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let first = status(&node, &shared, "cid-006-replay-0001");
        assert_eq!(first["result"]["last_append"]["outcome"], "inserted");
        let second = status(&node, &shared, "cid-006-replay-0002");
        assert_eq!(
            second["result"]["last_append"]["outcome"], "duplicate",
            "a repeat observation of the same fact must report duplicate"
        );
        assert_eq!(
            second["result"]["last_append"]["event_id"],
            first["result"]["last_append"]["event_id"]
        );
        assert_eq!(
            second["result"]["last_append"]["cursor"],
            first["result"]["last_append"]["cursor"]
        );
        assert_eq!(
            second["result"]["event_cursor"],
            first["result"]["event_cursor"]
        );

        // The contract's own maximum is accepted and clamped server side to 50.
        let page = replay(
            &node,
            &shared,
            "cid-006-replay-0003",
            json!({"after_cursor": 0, "limit": 1000}),
        );
        assert_eq!(page["jsonrpc"], "2.0");
        let events = page["result"]["events"]
            .as_array()
            .expect("events must be an array");
        assert!(
            !events.is_empty(),
            "the observation tick must have appended"
        );
        assert!(
            events.len() <= 50,
            "a 1000-row request must be clamped to the implementation page size"
        );
        assert_eq!(page["result"]["events"][0]["event_type"], HEALTH_EVENT_TYPE);

        let declared = [
            "event_id",
            "cursor",
            "event_type",
            "aggregate_type",
            "aggregate_id",
            "correlation_id",
            "causation_id",
            "source",
            "occurred_at",
            "payload",
            "contract_version",
            "schema_version",
        ];
        let mut previous = 0i64;
        for event in events {
            let cursor = event["cursor"].as_i64().expect("cursor is an integer");
            assert!(
                cursor > previous,
                "cursors must strictly increase: {cursor}"
            );
            previous = cursor;
            assert!(
                event["event_id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("evt-")),
                "every event_id carries the deterministic evt- prefix"
            );
            for key in event.as_object().expect("envelope is an object").keys() {
                assert!(
                    declared.contains(&key.as_str()),
                    "EventEnvelope must not carry the undeclared field {key}"
                );
            }
            assert!(
                event["payload"].is_object(),
                "payload is a JSON object, never a string blob"
            );
        }
        assert_eq!(page["result"]["next_cursor"].as_i64(), Some(previous));

        let tail = replay(
            &node,
            &shared,
            "cid-006-replay-0004",
            json!({"after_cursor": previous, "limit": 50}),
        );
        assert_eq!(
            tail["result"]["events"].as_array().map(Vec::len),
            Some(0),
            "a page after next_cursor repeats nothing"
        );
        assert_eq!(tail["result"]["next_cursor"].as_i64(), Some(previous));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// TC-041 failure/conflict paths: every out-of-contract request is refused
    /// before the store is read, with the same stable code.
    #[test]
    fn tc041_failure_event_replay_rejects_malformed_requests_before_any_read() {
        let dir = temp_dir("event-replay-invalid");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let cases = [
            ("negative cursor", json!({"after_cursor": -1, "limit": 10})),
            ("zero limit", json!({"after_cursor": 0, "limit": 0})),
            ("oversized limit", json!({"after_cursor": 0, "limit": 1001})),
            ("missing cursor", json!({"limit": 10})),
            ("missing limit", json!({"after_cursor": 0})),
            ("string cursor", json!({"after_cursor": "0", "limit": 10})),
            (
                "undeclared field",
                json!({"after_cursor": 0, "limit": 10, "database_path": "C:\\tampered.db"}),
            ),
        ];
        for (tag, params) in cases {
            let response = replay(
                &node,
                &shared,
                &format!("cid-006-replay-bad-{}", tag.replace(' ', "-")),
                params,
            );
            assert_eq!(
                response["error"]["code"], "IPC_INVALID_ARGUMENT",
                "{tag} must be refused"
            );
            assert_eq!(
                response["error"]["retryable"], false,
                "{tag} is not retryable"
            );
            assert!(
                response.get("result").is_none(),
                "{tag} must not return a page"
            );
        }

        // The empty store is a legitimate, empty page — not an error.
        let empty = replay(
            &node,
            &shared,
            "cid-006-replay-empty-01",
            json!({"after_cursor": 0, "limit": 50}),
        );
        assert_eq!(empty["result"]["events"].as_array().map(Vec::len), Some(0));
        assert_eq!(empty["result"]["next_cursor"].as_i64(), Some(0));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// TC-024: one logical fact has one deterministic `event_id`; observing it
    /// again is a `duplicate` at the same cursor, and the outbox projection is
    /// bounded and lease-free in its field set.
    #[test]
    fn tc024_success_a_repeat_observation_is_a_duplicate_at_the_same_cursor() {
        let dir = temp_dir("event-duplicate");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));

        let first = status(&node, &shared, "cid-006-dup-0000001");
        let second = status(&node, &shared, "cid-006-dup-0000002");
        let third = status(&node, &shared, "cid-006-dup-0000003");

        assert_eq!(first["result"]["last_append"]["outcome"], "inserted");
        assert_eq!(second["result"]["last_append"]["outcome"], "duplicate");
        assert_eq!(third["result"]["last_append"]["outcome"], "duplicate");
        assert_eq!(
            first["result"]["last_append"]["event_id"],
            third["result"]["last_append"]["event_id"]
        );
        assert_eq!(
            first["result"]["event_cursor"], third["result"]["event_cursor"],
            "a duplicate consumes no cursor"
        );
        assert_eq!(first["result"]["last_append"]["cursor"], 1);

        // The outbox row created with the first event exists exactly once and
        // its projection carries no payload, no error text and no owner string.
        let outbox = first["result"]["outbox"]
            .as_array()
            .expect("outbox is an array");
        assert_eq!(outbox.len(), 1, "one event, one dispatch record");
        let row = outbox[0].as_object().expect("row is an object");
        assert_eq!(
            first["result"]["outbox"][0]["state"], "processing",
            "the tick that enqueues the row still sees it before dispatch"
        );
        assert_eq!(first["result"]["outbox"][0]["attempts"], 0);
        assert_eq!(
            first["result"]["outbox"][0]["lease_owner_present"], true,
            "the enqueue-time lease is held by this instance"
        );
        assert_eq!(first["result"]["outbox"][0]["delivered_at"], Value::Null);
        for key in [
            "outbox_id",
            "action",
            "state",
            "attempts",
            "lease_owner_present",
            "delivered_at",
        ] {
            assert!(row.contains_key(key), "projection is missing {key}");
        }
        assert_eq!(row.len(), 6, "the projection is bounded to its six fields");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// TC-026 (CLIENT-TASK-I1.1-006-03): a row left `processing` by an
    /// interrupted instance is reclaimed by the successor's startup pass, then
    /// terminates as `dispatch_unknown` exactly once — a second pass adds no
    /// second attempt and no second event.
    #[test]
    fn tc026_success_a_restart_reclaims_the_dead_lease_and_terminates_once() {
        let dir = temp_dir("outbox-recovery");
        let db_path = dir.join("db-root").join("maestro.db");

        // Instance 1 appends the health fact and its dispatch record, then
        // "dies" before any dispatch pass ran.
        let crashed = {
            let node = migrated_node(dir.clone());
            let _ = node;
            let events = EventStoreRuntime::new(db_path.clone(), "inst-1".to_string());
            let db = events.open().expect("the migrated store opens");
            let append = events.append_transition(
                &db,
                "cid-006-crash-0000001",
                STATE_RUNNING,
                STATE_RUNNING,
            );
            assert_eq!(append.outcome, "inserted");
            let rows = OutboxRepository::new(&db)
                .recent(OUTBOX_PROJECTION_LIMIT)
                .expect("outbox is readable");
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].state, "processing");
            assert_eq!(rows[0].attempts, 0);
            assert_eq!(rows[0].lease_owner.as_deref(), Some("inst-1"));
            rows[0].outbox_id.clone()
        };

        // Instance 2 starts: the startup recovery pass must reclaim the dead
        // lease before the first request tick can claim it.
        let successor = EventStoreRuntime::new(db_path.clone(), "inst-2".to_string());
        assert_eq!(
            successor.reclaim_dead_leases("cid-006-recovery-0001"),
            1,
            "the dead owner's processing row must be reclaimed"
        );

        // The first tick projects the reclaimed row (pending, lease-free) and
        // then settles it as a single terminal unknown.
        let observation = successor.observe("cid-006-recovery-0002");
        let projected = observation
            .outbox
            .iter()
            .find(|row| row.outbox_id == crashed)
            .expect("the reclaimed row is still projected");
        assert_eq!(projected.state, "pending");
        assert_eq!(projected.attempts, 0);
        assert!(!projected.lease_owner_present, "reclaim released the lease");

        let db = successor.open().expect("store opens");
        let outbox = OutboxRepository::new(&db);
        assert_eq!(
            outbox
                .state_of(&crashed)
                .expect("state is readable")
                .as_deref(),
            Some("dispatch_unknown"),
            "an unregistered action terminates as dispatch_unknown"
        );
        let unknown_events = || {
            EventRepository::new(&db)
                .page(0, 50)
                .expect("page is readable")
                .events
                .into_iter()
                .filter(|event| event.event_type == UNKNOWN_EVENT_TYPE)
                .collect::<Vec<_>>()
        };
        assert_eq!(unknown_events().len(), 1, "exactly one unknown event");
        assert_eq!(
            unknown_events()[0].correlation_id.as_deref(),
            Some("cid-006-recovery-0002")
        );

        // A second tick must not attempt the terminal row again.
        assert_eq!(successor.dispatch_pass(&db, "cid-006-recovery-0003"), 0);
        let after = successor.observe("cid-006-recovery-0004");
        let settled = after
            .outbox
            .iter()
            .find(|row| row.outbox_id == crashed)
            .expect("the terminal row stays projected");
        assert_eq!(settled.state, "dispatch_unknown");
        assert_eq!(settled.attempts, 1, "one attempt only, ever");
        assert_eq!(unknown_events().len(), 1, "no second unknown event");
        // Two rows: the crashed one (terminated) and the successor's own first
        // observation, which is enqueued with its own fresh aggregate id.
        assert_eq!(OutboxRepository::new(&db).count().expect("count"), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Boundary: the `outbox` projection on `system.getStatus` never exceeds ten
    /// rows, whatever the store holds.
    #[test]
    fn tc026_boundary_the_outbox_projection_is_bounded_to_ten_rows() {
        let dir = temp_dir("outbox-bound");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let db_path = dir.join("db-root").join("maestro.db");
        let db = Db::open(&DbConfig::new(db_path.clone())).expect("store opens");
        let outbox = OutboxRepository::new(&db);
        for index in 0u32..12 {
            // Twelve distinct rows: the projection is what is bounded, so the
            // rows are enqueued directly instead of being de-duplicated as
            // identical health facts.
            let outbox_id = format!("obx-evt-{index:064x}");
            let inserted = outbox
                .enqueue(&NewOutbox {
                    outbox_id: outbox_id.clone(),
                    event_type: HEALTH_EVENT_TYPE.to_string(),
                    aggregate_type: HEALTH_AGGREGATE_TYPE.to_string(),
                    aggregate_id: "inst-1".to_string(),
                    idempotency_key: format!("idem-{outbox_id}"),
                    payload_json: json!({
                        "previous_state": STATE_RUNNING,
                        "state": STATE_STOPPED,
                    })
                    .to_string(),
                    state: maestro_infrastructure::sqlite::STATE_PROCESSING.to_string(),
                    lease_owner: Some("inst-1".to_string()),
                    lease_expires_at: Some(rfc3339_from_ms(
                        now_ms().saturating_add(rule::LEASE_TTL_MS),
                    )),
                    created_at: rfc3339_from_ms(now_ms().saturating_add(u64::from(index))),
                })
                .expect("enqueue");
            assert!(inserted.inserted, "row {index} must be new");
        }
        assert_eq!(outbox.count().expect("count"), 12);
        drop(db);

        let response = status(&node, &shared, "cid-006-bound-0000001");
        let outbox = response["result"]["outbox"]
            .as_array()
            .expect("outbox is an array");
        assert_eq!(outbox.len(), 10, "the projection is capped at ten rows");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// QA surviving mutant P5: the graceful stop must **not** drain the outbox.
    ///
    /// PCR constraint 6 / plan WP-03 hand the interrupted `processing` row to the
    /// successor: only the next instance's startup reclaim and its first request
    /// tick may settle it. A shutdown that claimed, delivered or
    /// `dispatch_unknown`-ed a row would destroy the frozen restart scenario's
    /// observable `processing` / `attempts = 0` state.
    #[test]
    fn tc106_shutdown_leaves_every_outbox_row_for_the_successor() {
        let dir = temp_dir("shutdown-no-drain");
        let node = migrated_node(dir.clone());
        let shared: Shared = Arc::new(Mutex::new(Seq::default()));
        let db_path = dir.join("db-root").join("maestro.db");

        // One row in each non-terminal state: an own live lease (which this
        // instance must never claim) and a due `pending` row (which a drain would
        // dispatch immediately).
        let leased_id = format!("obx-evt-{:064x}", 0xaa);
        let pending_id = format!("obx-evt-{:064x}", 0xbb);
        {
            let db = Db::open(&DbConfig::new(db_path.clone())).expect("store opens");
            let outbox = OutboxRepository::new(&db);
            for (outbox_id, state, lease_owner, lease_expires_at) in [
                (
                    leased_id.clone(),
                    maestro_infrastructure::sqlite::STATE_PROCESSING,
                    Some("inst-1".to_string()),
                    Some(rfc3339_from_ms(now_ms().saturating_add(rule::LEASE_TTL_MS))),
                ),
                (
                    pending_id.clone(),
                    maestro_infrastructure::sqlite::STATE_PENDING,
                    None,
                    None,
                ),
            ] {
                let inserted = outbox
                    .enqueue(&NewOutbox {
                        outbox_id: outbox_id.clone(),
                        event_type: HEALTH_EVENT_TYPE.to_string(),
                        aggregate_type: HEALTH_AGGREGATE_TYPE.to_string(),
                        aggregate_id: "inst-1".to_string(),
                        idempotency_key: format!("idem-{outbox_id}"),
                        payload_json: json!({
                            "previous_state": STATE_RUNNING,
                            "state": STATE_STOPPED,
                        })
                        .to_string(),
                        state: state.to_string(),
                        lease_owner,
                        lease_expires_at,
                        created_at: rfc3339_from_ms(now_ms()),
                    })
                    .expect("enqueue");
                assert!(inserted.inserted);
            }
            assert_eq!(outbox.count().expect("count"), 2);
        }

        let stopped = dispatch(
            &frame(
                "t0ken-value",
                "system.shutdown",
                "cid-006-nodrain-0001",
                json!({"mode": "graceful", "idempotency_key": "k-no-drain"}),
            ),
            &node,
            &shared,
        );
        assert_eq!(stopped["result"]["state"], "STOPPED");

        let db = Db::open(&DbConfig::new(db_path.clone())).expect("store reopens");
        let outbox = OutboxRepository::new(&db);
        assert_eq!(
            outbox
                .state_of(&leased_id)
                .expect("state readable")
                .as_deref(),
            Some("processing"),
            "the graceful stop must not touch the interrupted lease"
        );
        assert_eq!(
            outbox
                .state_of(&pending_id)
                .expect("state readable")
                .as_deref(),
            Some("pending"),
            "the graceful stop must not dispatch a due row"
        );
        let rows = outbox
            .recent(OUTBOX_PROJECTION_LIMIT)
            .expect("rows readable");
        for row in &rows {
            assert!(
                !["delivered", "dispatch_unknown", "dead_letter", "cancelled"]
                    .contains(&row.state.as_str()),
                "shutdown drained/terminated a row: {} is {}",
                row.outbox_id,
                row.state
            );
            assert_eq!(row.attempts, 0, "no attempt may be taken by the stop path");
        }
        // The stop appends one lifecycle event and its own row, never a dispatch
        // record: exactly three rows, and no `outbox.dispatch.unknown` event.
        assert_eq!(outbox.count().expect("count"), 3);
        let unknown = EventRepository::new(&db)
            .page(0, 50)
            .expect("page readable")
            .events
            .into_iter()
            .filter(|event| event.event_type == UNKNOWN_EVENT_TYPE)
            .count();
        assert_eq!(unknown, 0, "the stop path must not terminate a dispatch");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
