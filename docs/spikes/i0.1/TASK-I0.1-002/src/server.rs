//! The daemon: ACL'd listener, token handshake, idempotent command RPC and an
//! event stream with resume-from-seq.
//!
//! One process, no async runtime: one acceptor thread per transport, one reader
//! thread per connection, and publishers that write NDJSON frames into the same
//! `Arc<Framed>` (serialised by an outbound mutex).

#![cfg(windows)]

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use crate::build_info;
use crate::error_code;
use crate::token::{self, TokenError};
use crate::transport::{self, Listener, PeerInfo, Poll, Session, Transport, TransportError};
use crate::util::{format_utc, hex, now_unix, random_bytes};

/// Handshake file name inside the per-session private directory.
pub const HANDSHAKE_FILE: &str = "handshake.json";
pub const HEARTBEAT_INTERVAL_MS: u64 = 150;

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub transport: Transport,
    pub session: String,
    pub ttl_secs: i64,
    pub parent_pid: Option<u32>,
}

impl DaemonConfig {
    pub fn new(transport: Transport, session: &str, ttl_secs: i64) -> Self {
        Self {
            transport,
            session: session.to_string(),
            ttl_secs,
            parent_pid: None,
        }
    }
}

/// The event log plus its subscribers, guarded by one lock so that "snapshot +
/// register" is atomic and a resumed stream can never miss or duplicate an event.
#[derive(Default)]
struct EventBus {
    items: Vec<Value>,
    next_seq: u64,
    emitted: u64,
    subs: Vec<Weak<Session>>,
}

pub struct ServerState {
    pub key: Vec<u8>,
    pub pid: u32,
    pub transport: Transport,
    pub endpoint: Mutex<String>,
    pub acl_json: Mutex<Value>,
    pub ttl_secs: i64,
    pub started: Instant,
    pub started_at_utc: String,
    bus: Mutex<EventBus>,
    processed: Mutex<HashMap<String, String>>,
    executed: AtomicU64,
    replays: AtomicU64,
    rejections: Mutex<Vec<Value>>,
    auth_ok: AtomicU64,
}

impl ServerState {
    fn new(transport: Transport, key: Vec<u8>, ttl_secs: i64) -> Self {
        Self {
            key,
            pid: std::process::id(),
            transport,
            endpoint: Mutex::new(String::new()),
            acl_json: Mutex::new(Value::Null),
            ttl_secs,
            started: Instant::now(),
            started_at_utc: format_utc(now_unix()),
            bus: Mutex::new(EventBus::default()),
            processed: Mutex::new(HashMap::new()),
            executed: AtomicU64::new(0),
            replays: AtomicU64::new(0),
            rejections: Mutex::new(Vec::new()),
            auth_ok: AtomicU64::new(0),
        }
    }

    pub fn endpoint(&self) -> String {
        self.endpoint
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn transport_acl(&self) -> Value {
        self.acl_json
            .lock()
            .map(|g| g.clone())
            .unwrap_or(Value::Null)
    }

    pub fn uptime_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub fn events_emitted(&self) -> u64 {
        self.bus.lock().map(|g| g.emitted).unwrap_or(0)
    }

    pub fn stats(&self) -> Value {
        json!({
            "auth_ok": self.auth_ok.load(Ordering::SeqCst),
            "auth_rejected": self.rejections.lock().map(|r| r.len()).unwrap_or(0),
            "commands_executed": self.executed.load(Ordering::SeqCst),
            "idempotent_replays": self.replays.load(Ordering::SeqCst),
            "events_emitted": self.events_emitted(),
        })
    }

    /// Append an event and fan it out. Returns its `seq`.
    pub fn emit(&self, kind: &str, data: Value) -> u64 {
        if std::env::var("IPC_SPIKE_TRACE").is_ok() {
            eprintln!("emit-enter kind={kind}");
        }
        let mut bus = self.bus.lock().unwrap_or_else(|e| e.into_inner());
        bus.next_seq += 1;
        bus.emitted += 1;
        let seq = bus.next_seq;
        let at = now_unix();
        let frame = json!({
            "type": "event",
            "seq": seq,
            "kind": kind,
            "at_utc": format_utc(at),
            "at_unix": at,
            "data": data,
        });
        if std::env::var("IPC_SPIKE_TRACE").is_ok() {
            eprintln!("emit-locked seq={seq}");
        }
        bus.items.push(frame.clone());
        let mut live: Vec<Weak<Session>> = Vec::with_capacity(bus.subs.len());
        let mut delivered = 0usize;
        for weak in bus.subs.drain(..) {
            let Some(sub) = weak.upgrade() else { continue };
            // Enqueue only: the subscriber's own thread performs the write.
            sub.enqueue_json(&frame);
            delivered += 1;
            live.push(Arc::downgrade(&sub));
        }
        bus.subs = live;
        if std::env::var("IPC_SPIKE_TRACE").is_ok() {
            eprintln!("emit seq={seq} kind={kind} deliver={delivered}");
        }
        seq
    }

    /// Register `sub` and replay everything after `resume_from_seq`; returns
    /// `(replayed, last_emitted_seq)`. Registration and replay happen under the
    /// same lock, so a live event can neither slip in between nor be lost.
    fn subscribe(&self, sub: &Arc<Session>, resume_from_seq: u64) -> (u64, u64) {
        let mut bus = self.bus.lock().unwrap_or_else(|e| e.into_inner());
        // Register first: any event emitted from now on reaches this subscriber,
        // and it cannot be emitted in the middle of the replay below.
        bus.subs.push(Arc::downgrade(sub));
        let mut replayed = 0u64;
        for item in bus.items.iter() {
            let seq = item.get("seq").and_then(Value::as_u64).unwrap_or(0);
            if seq > resume_from_seq {
                sub.enqueue_json(item);
                replayed += 1;
            }
        }
        let next_seq = bus.next_seq;
        (replayed, next_seq)
    }

    fn record_rejection(&self, frame: &Value) {
        if let Ok(mut guard) = self.rejections.lock() {
            guard.push(frame.clone());
        }
    }
}

/// Create the per-session directory with an explicit SYSTEM + current-user DACL.
pub fn prepare_session_dir(session: &str) -> Result<PathBuf, TransportError> {
    let dir = transport::session_dir(session);
    crate::acl::create_private_dir(&dir)
        .map_err(|e| TransportError::new(error_code::HANDSHAKE_FILE_FAILED, e))?;
    Ok(dir)
}

fn write_handshake(dir: &Path, state: &ServerState) -> Result<PathBuf, TransportError> {
    let path = dir.join(HANDSHAKE_FILE);
    let tmp = dir.join(format!("{HANDSHAKE_FILE}.tmp"));
    let payload = json!({
        "protocol": "maestro-ipc-spike/1",
        "note": "holding a read allowance on this DACL-protected file is the authorization primitive; the token is the only thing sent over the wire",
        "product": build_info::PRODUCT,
        "version": build_info::VERSION,
        "git_sha": build_info::git_sha(),
        "session": dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "transport": state.transport.as_str(),
        "endpoint": state.endpoint(),
        "pid": state.pid,
        "token_ttl_secs": state.ttl_secs,
        "key_hex": hex(&state.key),
        "acl": state.transport_acl(),
        "created_at_utc": state.started_at_utc,
    });
    {
        let mut file = std::fs::File::create(&tmp).map_err(|e| {
            TransportError::new(
                error_code::HANDSHAKE_FILE_FAILED,
                format!("create {} failed: {e}", tmp.display()),
            )
        })?;
        file.write_all(payload.to_string().as_bytes())
            .map_err(|e| TransportError::new(error_code::HANDSHAKE_FILE_FAILED, e.to_string()))?;
        file.sync_all().ok();
    }
    std::fs::rename(&tmp, &path).map_err(|e| {
        TransportError::new(
            error_code::HANDSHAKE_FILE_FAILED,
            format!("rename to {} failed: {e}", path.display()),
        )
    })?;
    let audit = crate::acl::audit_path_dacl(&path)
        .map_err(|e| TransportError::new(error_code::HANDSHAKE_FILE_FAILED, e))?;
    if audit.has_everyone || audit.has_anonymous {
        return Err(TransportError::new(
            error_code::HANDSHAKE_FILE_FAILED,
            format!(
                "handshake file DACL leaked (everyone={} anonymous={})",
                audit.has_everyone, audit.has_anonymous
            ),
        ));
    }
    Ok(path)
}

fn describe(state: &ServerState) -> Value {
    json!({
        "transport": state.transport.as_str(),
        "version": build_info::VERSION,
        "git_sha": build_info::git_sha(),
        "pid": state.pid,
        "transport_acl": state.transport_acl(),
        "token_ttl_secs": state.ttl_secs,
        "events_emitted": state.events_emitted(),
        "commands_executed": state.executed.load(Ordering::SeqCst),
        "idempotent_replays": state.replays.load(Ordering::SeqCst),
        "auth_ok": state.auth_ok.load(Ordering::SeqCst),
        "auth_rejected": state.rejections.lock().map(|r| r.len()).unwrap_or(0),
        "uptime_ms": state.uptime_ms(),
        "started_at_utc": state.started_at_utc,
    })
}

fn ping(state: &ServerState) -> Value {
    json!({
        "server_time_utc": format_utc(now_unix()),
        "server_time_unix": now_unix(),
        "uptime_ms": state.uptime_ms(),
        "transport": state.transport.as_str(),
    })
}

fn reject_and_close(
    state: &Arc<ServerState>,
    framed: &Arc<Session>,
    err: &TokenError,
    peer: &PeerInfo,
    correlation_id: Option<&str>,
) {
    let mut frame = token::rejection_frame(err, peer.client_pid, state.transport.as_str());
    if let Some(id) = correlation_id {
        frame["correlation_id"] = json!(id);
    }
    state.record_rejection(&frame);
    framed.enqueue_json(&frame);
    // Flush before the caller returns and drops the connection: a rejection the
    // peer never receives would look like a plain disconnect.
    let _ = framed.flush();
    eprintln!(
        "auth_rejected {}",
        json!({
            "error_code": err.code(),
            "reason": err.reason(),
            "transport": state.transport.as_str(),
            "peer_pid": peer.client_pid,
            "peer_address": peer.address,
        })
    );
}

/// Handle one connection: handshake first, then commands/events until EOF.
///
/// The whole conversation runs on this thread, which also performs every write:
/// there is never a blocking read pending while a frame is being flushed.
pub fn handle_connection(state: Arc<ServerState>, framed: Arc<Session>) {
    let peer = framed.peer();
    let first = match next_frame(&framed, Duration::from_secs(5)) {
        Ok(Some(frame)) => frame,
        _ => return,
    };
    let parsed: Value = match serde_json::from_str(&first) {
        Ok(value) => value,
        Err(_) => {
            reject_and_close(
                &state,
                &framed,
                &TokenError::Invalid("frame_not_json"),
                &peer,
                None,
            );
            return;
        }
    };
    let op = parsed.get("op").and_then(Value::as_str).unwrap_or("");
    if op != "auth" {
        // Any first frame that is not an auth frame is a missing-token attempt.
        let correlation_id = parsed.get("correlation_id").and_then(Value::as_str);
        reject_and_close(&state, &framed, &TokenError::Missing, &peer, correlation_id);
        return;
    }
    let token_text = parsed.get("token").and_then(Value::as_str);
    let claims = match token::verify(&state.key, token_text, now_unix(), peer.client_pid) {
        Ok(claims) => claims,
        Err(err) => {
            let correlation_id = parsed.get("correlation_id").and_then(Value::as_str);
            reject_and_close(&state, &framed, &err, &peer, correlation_id);
            return;
        }
    };
    state.auth_ok.fetch_add(1, Ordering::SeqCst);
    framed.enqueue_json(&json!({
        "type": "auth_ok",
        "scope": claims.scope,
        "nonce": claims.nonce,
        "expires_at_unix": claims.expires_at_unix,
        "peer_pid": peer.client_pid,
        "transport": state.transport.as_str(),
    }));

    let mut last_activity = Instant::now();
    loop {
        // Flush before waiting: a response enqueued by the previous turn leaves
        // immediately, in every transport.
        if framed.flush().is_err() {
            return;
        }
        // Spin (yield) for 1 ms after the last message so an active
        // request/response cycle pays no timer wake-up at all, then sleep 1 ms
        // between peeks so an idle connection does not burn a core. Windows
        // condition-variable timeouts are millisecond-granular, so a
        // sub-millisecond timeout is strictly worse than spinning.
        let backoff = next_backoff(last_activity.elapsed());
        let frame = match framed.poll(backoff) {
            Ok(Poll::Line(line)) => {
                last_activity = Instant::now();
                line
            }
            Ok(Poll::Idle) => continue,
            Ok(Poll::Eof) | Err(_) => return,
        };
        {
        let msg: Value = match serde_json::from_str(&frame) {
            Ok(value) => value,
            Err(_) => {
                framed.enqueue_json(&json!({
                    "type": "response",
                    "status": "error",
                    "error_code": error_code::BAD_FRAME,
                }));
                break;
            }
        };
        let correlation_id = msg
            .get("correlation_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match msg.get("op").and_then(Value::as_str).unwrap_or("") {
            "command" => {
                let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
                if correlation_id.is_empty() {
                    framed.enqueue_json(&json!({
                        "type": "response",
                        "status": "error",
                        "error_code": error_code::BAD_FRAME,
                        "detail": "correlation_id is required",
                    }));
                    continue;
                }
                // Idempotency: a repeated correlation_id must not re-run the method.
                let cached = state
                    .processed
                    .lock()
                    .ok()
                    .and_then(|g| g.get(&correlation_id).cloned());
                if let Some(cached_result) = cached {
                    state.replays.fetch_add(1, Ordering::SeqCst);
                    let result: Value = serde_json::from_str(&cached_result).unwrap_or(Value::Null);
                    framed.enqueue_json(&json!({
                        "type": "response",
                        "correlation_id": correlation_id,
                        "method": method,
                        "status": "ok",
                        "idempotent_replay": true,
                        "result": result,
                    }));
                    continue;
                }
                let (status, result, error) = match method {
                    "ping" => ("ok", Some(ping(&state)), None),
                    "describe" => ("ok", Some(describe(&state)), None),
                    _ => (
                        "error",
                        None,
                        Some((
                            error_code::UNKNOWN_METHOD,
                            format!("unknown method {method}"),
                        )),
                    ),
                };
                if let Some(result) = &result {
                    state.executed.fetch_add(1, Ordering::SeqCst);
                    if let Ok(mut guard) = state.processed.lock() {
                        guard.insert(correlation_id.clone(), result.to_string());
                    }
                    state.emit(
                        "command.completed",
                        json!({
                            "correlation_id": correlation_id,
                            "method": method,
                            "transport": state.transport.as_str(),
                        }),
                    );
                    framed.enqueue_json(&json!({
                        "type": "response",
                        "correlation_id": correlation_id,
                        "method": method,
                        "status": status,
                        "idempotent_replay": false,
                        "result": result,
                    }));
                } else {
                    let (code, detail) =
                        error.unwrap_or((error_code::UNKNOWN_METHOD, String::new()));
                    framed.enqueue_json(&json!({
                        "type": "response",
                        "correlation_id": correlation_id,
                        "method": method,
                        "status": "error",
                        "error_code": code,
                        "detail": detail,
                    }));
                }
            }
            "subscribe" => {
                let resume_from = msg
                    .get("resume_from_seq")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let (replayed, upto) = state.subscribe(&framed, resume_from);
                framed.enqueue_json(&json!({
                    "type": "subscribed",
                    "correlation_id": correlation_id,
                    "from_seq": resume_from,
                    "replayed": replayed,
                    "upto_seq": upto,
                    "events_emitted": state.events_emitted(),
                }));
            }
            "bye" => {
                framed.enqueue_json(&json!({
                    "type": "response",
                    "correlation_id": correlation_id,
                    "status": "ok",
                    "result": {"closed": true},
                }));
                let _ = framed.flush();
                break;
            }
            other => {
                framed.enqueue_json(&json!({
                    "type": "response",
                    "correlation_id": correlation_id,
                    "status": "error",
                    "error_code": error_code::UNKNOWN_OP,
                    "detail": format!("unknown op {other}"),
                }));
            }
        }
        }
    }
}

/// Escalating idle wait: a request/response loop never pays a fixed interval,
/// and a quiet connection wakes a few times per millisecond at worst.
fn next_backoff(idle_for: Duration) -> Duration {
    if idle_for < Duration::from_millis(1) {
        Duration::ZERO
    } else {
        Duration::from_millis(1)
    }
}

/// Read the next frame with a deadline (used for the handshake). Returns `None`
/// on EOF or when the deadline passes without a complete frame.
fn next_frame(framed: &Arc<Session>, timeout: Duration) -> std::io::Result<Option<String>> {
    match framed.poll_until(timeout)? {
        Poll::Line(line) => Ok(Some(line)),
        Poll::Eof | Poll::Idle => Ok(None),
    }
}

fn start_listener(
    state: &Arc<ServerState>,
    cfg: &DaemonConfig,
) -> Result<Listener, TransportError> {
    let handler_state = Arc::clone(state);
    let handler: transport::AcceptHandler = Arc::new(move |framed: Arc<Session>| {
        handle_connection(Arc::clone(&handler_state), framed);
    });
    match cfg.transport {
        Transport::Pipe => transport::start_pipe(&cfg.session, handler),
        Transport::Tcp => transport::start_tcp(handler),
        Transport::Unix => transport::start_unix(&cfg.session, handler),
    }
}

/// Run the daemon in the foreground until killed or until the parent disappears.
pub fn run_daemon(cfg: DaemonConfig) -> i32 {
    let dir = match prepare_session_dir(&cfg.session) {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!(
                "{}",
                json!({"ok": false, "error_code": err.code, "detail": err.detail})
            );
            return 2;
        }
    };
    let key = random_bytes(32);
    let state = Arc::new(ServerState::new(cfg.transport, key, cfg.ttl_secs));

    // A stale AF_UNIX socket file from a previous run makes `bind` fail with
    // WSAEADDRINUSE; remove only the file this session owns.
    if cfg.transport == Transport::Unix {
        let _ = std::fs::remove_file(transport::unix_path(&cfg.session));
    }

    let listener = match start_listener(&state, &cfg) {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!(
                "{}",
                json!({"ok": false, "error_code": err.code, "detail": err.detail})
            );
            return if err.code == error_code::TCP_PORT_IN_USE
                || err.code == error_code::UNIX_SOCKET_PATH_IN_USE
            {
                4
            } else {
                3
            };
        }
    };
    if let Ok(mut endpoint) = state.endpoint.lock() {
        *endpoint = listener.endpoint.clone();
    }
    if let Ok(mut acl) = state.acl_json.lock() {
        *acl = listener.acl_json();
    }

    let handshake = match write_handshake(&dir, &state) {
        Ok(path) => path,
        Err(err) => {
            eprintln!(
                "{}",
                json!({"ok": false, "error_code": err.code, "detail": err.detail})
            );
            return 2;
        }
    };

    state.emit(
        "daemon.started",
        json!({
            "transport": cfg.transport.as_str(),
            "endpoint": listener.endpoint,
            "token_ttl_secs": cfg.ttl_secs,
        }),
    );

    // Heartbeats keep the stream non-empty so a reconnect always has a gap.
    let heartbeat_state = Arc::clone(&state);
    thread::spawn(move || loop {
        thread::sleep(Duration::from_millis(HEARTBEAT_INTERVAL_MS));
        if std::env::var("IPC_SPIKE_TRACE").is_ok() {
            eprintln!("hb-tick uptime={}", heartbeat_state.uptime_ms());
        }
        heartbeat_state.emit(
            "daemon.heartbeat",
            json!({"uptime_ms": heartbeat_state.uptime_ms()}),
        );
    });

    eprintln!(
        "ready {}",
        json!({
            "transport": cfg.transport.as_str(),
            "endpoint": listener.endpoint,
            "session": cfg.session,
            "pid": state.pid,
            "handshake": handshake.display().to_string(),
            "acl_enforceable": listener.acl_enforceable,
        })
    );

    if let Some(parent) = cfg.parent_pid {
        let dir_for_exit = dir.clone();
        let session = cfg.session.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(200));
            // Never linger after the process that owns this daemon is gone, and
            // never survive long enough to become an orphan.
            let stop = !process_alive(parent) || !dir_for_exit.join(HANDSHAKE_FILE).exists();
            if stop {
                let _ = std::fs::remove_file(transport::unix_path(&session));
                cleanup_session_dir(&dir_for_exit);
                std::process::exit(0);
            }
        });
    }

    // Park forever; the process is meant to be killed by its owner.
    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}

fn cleanup_session_dir(dir: &PathBuf) {
    let handshake = dir.join(HANDSHAKE_FILE);
    let tmp = dir.join(format!("{HANDSHAKE_FILE}.tmp"));
    let _ = std::fs::remove_file(tmp);
    let _ = std::fs::remove_file(handshake);
    let _ = std::fs::remove_dir(dir);
}

fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: query-only handle, closed immediately.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == STILL_ACTIVE as u32
    }
}

/// `true` when something is listening on the endpoint (any answer proves it,
/// including an `AUTH_REQUIRED` refusal).
pub fn probe_endpoint(transport: Transport, endpoint: &str) -> bool {
    match transport::connect(transport, endpoint) {
        Ok(framed) => {
            let _ =
                framed.write_line(r#"{"op":"command","correlation_id":"probe","method":"ping"}"#);
            matches!(framed.read_frame(), Ok(Some(_)))
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::Conn;

    struct NullConn;
    impl Conn for NullConn {
        fn read_blocking(&self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Ok(0)
        }
        fn try_read(&self, _buf: &mut [u8]) -> std::io::Result<crate::transport::ReadOutcome> {
            Ok(crate::transport::ReadOutcome::Eof)
        }
        fn send_all(&self, _buf: &[u8]) -> std::io::Result<()> {
            Ok(())
        }
        fn peer(&self) -> PeerInfo {
            PeerInfo {
                transport: "null".to_string(),
                client_pid: None,
                address: None,
                identity_source: "test".to_string(),
            }
        }
    }

    fn state() -> Arc<ServerState> {
        Arc::new(ServerState::new(Transport::Pipe, vec![7u8; 32], 30))
    }

    #[test]
    fn tc_024_event_seq_is_monotonic_without_gaps_or_duplicates() {
        let state = state();
        let mut seqs = Vec::new();
        for i in 0..5 {
            seqs.push(state.emit("daemon.heartbeat", json!({"i": i})));
        }
        assert_eq!(seqs, vec![1, 2, 3, 4, 5]);
        assert_eq!(state.events_emitted(), 5);
        let bus = state.bus.lock().unwrap();
        let logged: Vec<u64> = bus
            .items
            .iter()
            .map(|e| e["seq"].as_u64().unwrap())
            .collect();
        assert_eq!(logged, seqs);
    }

    #[test]
    fn tc_024_subscribe_from_seq_replays_exactly_the_gap() {
        let state = state();
        for i in 1..=3 {
            state.emit("daemon.heartbeat", json!({"i": i}));
        }
        let sub = Session::new(Arc::new(NullConn));
        let (replayed, upto) = state.subscribe(&sub, 1);
        assert_eq!(replayed, 2, "only seq 2 and 3 are in the gap");
        assert_eq!(upto, 3);
        // Subscribing again at the head replays nothing.
        let (replayed_head, _) = state.subscribe(&sub, 3);
        assert_eq!(replayed_head, 0);
    }

    #[test]
    fn tc_024_resubscribe_at_zero_replays_the_whole_log_once() {
        let state = state();
        state.emit("daemon.started", json!({}));
        state.emit("command.completed", json!({}));
        let sub = Session::new(Arc::new(NullConn));
        let (replayed, upto) = state.subscribe(&sub, 0);
        assert_eq!(replayed, 2);
        assert_eq!(upto, 2);
    }

    #[test]
    fn describe_reports_the_transport_and_counts() {
        let state = state();
        if let Ok(mut endpoint) = state.endpoint.lock() {
            *endpoint = "pipe-test".to_string();
        }
        let described = describe(&state);
        assert_eq!(described["transport"], "pipe");
        assert_eq!(
            described["pid"].as_u64().unwrap(),
            std::process::id() as u64
        );
        assert_eq!(described["token_ttl_secs"], 30);
        assert!(described["transport_acl"].is_null() || described["transport_acl"].is_object());
    }

    #[test]
    fn ping_reports_a_server_side_clock() {
        let state = state();
        let pong = ping(&state);
        let at = pong["server_time_unix"].as_i64().expect("unix time");
        assert!((now_unix() - at).abs() <= 2);
        assert!(pong["server_time_utc"].as_str().unwrap().ends_with('Z'));
    }

    #[test]
    fn handshake_file_is_written_inside_a_restricted_directory() {
        let session = format!("unit-{}", std::process::id());
        let dir = prepare_session_dir(&session).expect("session dir");
        let state = state();
        let path = write_handshake(&dir, &state).expect("handshake");
        let text = std::fs::read_to_string(&path).expect("read handshake");
        let parsed: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(parsed["transport"], "pipe");
        assert_eq!(parsed["key_hex"].as_str().unwrap().len(), 64);
        assert!(parsed["note"].as_str().unwrap().contains("authorization"));
        cleanup_session_dir(&dir);
        assert!(!dir.exists());
    }
}
