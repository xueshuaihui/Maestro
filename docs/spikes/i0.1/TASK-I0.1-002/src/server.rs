//! Minimal Daemon-side IPC endpoint used to measure and verify the transport decision.
//!
//! Scope is deliberately narrow: authentication handshake, four contract commands
//! (`system.getVersion`, `system.getStatus`, `event.replay`, `event.subscribe`),
//! `system.shutdown`, and live event delivery. No domain behaviour is implemented here —
//! I0.1 must not pre-build production services.

use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::endpoint::{EndpointError, EndpointPolicy};
use crate::events::{EventLog, SpikeEvent};
use crate::rpc::{
    codes, encode_frame, version_info, ErrorBody, ErrorResponse, Notification, Request,
    SuccessResponse, CONTRACT_VERSION, PRODUCT_VERSION,
};
use crate::token::{redact, TokenStore, VerifyOutcome};
use crate::transport::{self, PeerInfo, Stream, TransportKind};
use crate::util;

/// Contract method used for the handshake.
///
/// `contracts/commands.yaml` 1.4.0 defines no authentication command, so the Spike owns
/// this name and records the gap as an ADR input instead of editing the shared contract.
pub const HANDSHAKE_METHOD: &str = "session.authenticate";
/// NDJSON framing chosen for the Spike; framing is unspecified in `contracts/`.
pub const FRAMING: &str = "ndjson";
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// Daemon configuration.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub transport: TransportKind,
    pub runtime_dir: PathBuf,
    pub socket_name: String,
    pub token_ttl: Duration,
    /// UID allowed to connect over UDS.
    ///
    /// `None` means "the uid this process runs as". A daemon started as a service account
    /// will need this to name the interactive user's uid explicitly.
    pub allowed_uid: Option<u32>,
}

impl ServerConfig {
    pub fn new(transport: TransportKind, runtime_dir: impl Into<PathBuf>) -> Self {
        Self {
            transport,
            runtime_dir: runtime_dir.into(),
            socket_name: "maestro-ipc.sock".to_string(),
            token_ttl: Duration::from_secs(120),
            allowed_uid: None,
        }
    }
}

/// Failure modes when starting a daemon.
#[derive(Debug)]
pub enum StartError {
    Endpoint(EndpointError),
    Transport(io::Error),
    Io(io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Endpoint(e) => write!(f, "endpoint rejected: {e}"),
            Self::Transport(e) => write!(f, "transport unavailable: {e}"),
            Self::Io(e) => write!(f, "io failure: {e}"),
            Self::Json(e) => write!(f, "json failure: {e}"),
        }
    }
}

impl std::error::Error for StartError {}

impl From<EndpointError> for StartError {
    fn from(value: EndpointError) -> Self {
        Self::Endpoint(value)
    }
}

impl From<io::Error> for StartError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for StartError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

/// Connection counters surfaced in `system.getStatus` and in the evidence package.
#[derive(Debug, Default)]
pub struct Stats {
    pub accepted: AtomicU64,
    pub rejected_peer: AtomicU64,
    pub rejected_unauth: AtomicU64,
    pub authenticated: AtomicU64,
    pub commands: AtomicU64,
    pub event_deliveries: AtomicU64,
}

impl Stats {
    pub fn snapshot(&self) -> Value {
        json!({
            "accepted": self.accepted.load(Ordering::SeqCst),
            "rejected_peer": self.rejected_peer.load(Ordering::SeqCst),
            "rejected_unauth": self.rejected_unauth.load(Ordering::SeqCst),
            "authenticated": self.authenticated.load(Ordering::SeqCst),
            "commands": self.commands.load(Ordering::SeqCst),
            "event_deliveries": self.event_deliveries.load(Ordering::SeqCst),
        })
    }
}

/// Public handshake document written next to the socket.
///
/// Contains the bearer token, therefore it is written `0600` inside a `0700` directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandshakeFile {
    pub schema: String,
    pub transport: String,
    pub endpoint: String,
    pub framing: String,
    pub handshake_method: String,
    pub token: String,
    pub token_issued_at: String,
    pub token_expires_at: String,
    pub token_ttl_seconds: u64,
    pub daemon_pid: u32,
    pub runtime_dir: String,
    pub contract_version: String,
    pub product_version: String,
}

impl HandshakeFile {
    pub fn path_in(runtime_dir: &Path) -> PathBuf {
        runtime_dir.join("handshake.json")
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let mode = std::fs::metadata(path)?.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("handshake file mode {mode:o} is more permissive than 0600"),
            ));
        }
        let raw = std::fs::read_to_string(path)?;
        serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        let encoded = serde_json::to_vec_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(&encoded)?;
        file.flush()?;
        // `mode()` only applies at creation; enforce on rewrite as well.
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        Ok(())
    }
}

struct ServerState {
    tokens: Mutex<TokenStore>,
    token_expires_at: String,
    events: Arc<EventLog>,
    stats: Arc<Stats>,
    expected_uid: u32,
    shutdown: Arc<AtomicBool>,
    transport: TransportKind,
}

/// Running daemon handle. Dropping it stops the accept loop.
pub struct Daemon {
    pub handshake: HandshakeFile,
    pub handshake_path: PathBuf,
    pub events: Arc<EventLog>,
    pub stats: Arc<Stats>,
    socket_path: Option<PathBuf>,
    state: Arc<ServerState>,
    thread: Option<JoinHandle<()>>,
}

impl Daemon {
    pub fn start(config: &ServerConfig) -> Result<Self, StartError> {
        let policy = EndpointPolicy::new(&config.runtime_dir)?;
        let socket_path = match config.transport {
            TransportKind::Uds => Some(policy.resolve(&config.socket_name)?),
            TransportKind::Loopback => None,
            TransportKind::NamedPipe => {
                return Err(StartError::Transport(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "Named Pipe listener unavailable on this OS",
                )))
            }
        };

        let bind_path = socket_path
            .clone()
            .unwrap_or_else(|| policy.root().join("loopback-unused"));
        let (listener, endpoint) =
            transport::bind(config.transport, &bind_path).map_err(StartError::Transport)?;
        listener.set_nonblocking(true)?;

        let mut tokens = TokenStore::new(config.token_ttl);
        let (token, _expires_at) = tokens.mint();
        let issued_at = util::now_unix();
        let token_expires_at = util::rfc3339(issued_at + config.token_ttl.as_secs());

        let stats = Arc::new(Stats::default());
        let events = Arc::new(EventLog::new());
        let shutdown = Arc::new(AtomicBool::new(false));
        let state = Arc::new(ServerState {
            tokens: Mutex::new(tokens),
            token_expires_at: token_expires_at.clone(),
            events: events.clone(),
            stats: stats.clone(),
            expected_uid: config.allowed_uid.unwrap_or_else(transport::current_uid),
            shutdown: shutdown.clone(),
            transport: config.transport,
        });

        let handshake = HandshakeFile {
            schema: "maestro-ipc-handshake/1".to_string(),
            transport: config.transport.as_str().to_string(),
            endpoint: endpoint.clone(),
            framing: FRAMING.to_string(),
            handshake_method: HANDSHAKE_METHOD.to_string(),
            token: token.clone(),
            token_issued_at: util::rfc3339(issued_at),
            token_expires_at,
            token_ttl_seconds: config.token_ttl.as_secs(),
            daemon_pid: std::process::id(),
            runtime_dir: policy.root().display().to_string(),
            contract_version: CONTRACT_VERSION.to_string(),
            product_version: PRODUCT_VERSION.to_string(),
        };
        let handshake_path = HandshakeFile::path_in(policy.root());
        handshake.save(&handshake_path)?;

        events.append(
            "daemon.health.changed",
            "daemon",
            &format!("daemon-{}", std::process::id()),
            json!({"state": "ready", "transport": config.transport.as_str()}),
            None,
        );

        let accept_state = state.clone();
        let thread = thread::spawn(move || accept_loop(listener, accept_state));

        eprintln!(
            "[maestro-ipc-spike] corr=startup transport={} endpoint={} token={} handshake={}",
            config.transport.as_str(),
            endpoint,
            redact(&token),
            handshake_path.display()
        );

        Ok(Self {
            handshake,
            handshake_path,
            events,
            stats,
            socket_path,
            state,
            thread: Some(thread),
        })
    }

    /// Signal shutdown, join the accept loop and clean up runtime artifacts.
    pub fn stop(&mut self) {
        self.state.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        if let Some(path) = &self.socket_path {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_file(&self.handshake_path);
    }

    pub fn is_shutdown(&self) -> bool {
        self.state.shutdown.load(Ordering::SeqCst)
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.stop();
        }
    }
}

// Hand-written so that the token never appears in a debug print.
impl fmt::Debug for Daemon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Daemon")
            .field("transport", &self.handshake.transport)
            .field("endpoint", &self.handshake.endpoint)
            .field("handshake_path", &self.handshake_path)
            .finish_non_exhaustive()
    }
}

fn accept_loop(listener: transport::Listener, state: Arc<ServerState>) {
    while !state.shutdown.load(Ordering::SeqCst) {
        match transport::accept(&listener) {
            Ok((stream, peer)) => {
                let conn_state = state.clone();
                thread::spawn(move || handle_connection(stream, peer, conn_state));
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => {
                if !state.shutdown.load(Ordering::SeqCst) {
                    eprintln!("[maestro-ipc-spike] corr=accept accept_failed error={e}");
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

fn handle_connection(stream: Stream, peer: PeerInfo, state: Arc<ServerState>) {
    state.stats.accepted.fetch_add(1, Ordering::SeqCst);
    let correlation = format!("conn-{}", util::random_hex(6));

    // Fail closed: a UDS peer whose credentials cannot be read is not trusted.
    if state.transport == TransportKind::Uds && peer.uid != Some(state.expected_uid) {
        state.stats.rejected_peer.fetch_add(1, Ordering::SeqCst);
        eprintln!(
            "[maestro-ipc-spike] corr={correlation} decision=reject reason=peer_uid_mismatch peer={}",
            peer.addr
        );
        if let Ok(mut writer) = stream.try_clone() {
            let _ = write_frame(
                &mut writer,
                &ErrorResponse::new(
                    Value::from(0),
                    ErrorBody::new(
                        codes::FORBIDDEN_PEER,
                        "caller uid is not the daemon user",
                        false,
                    )
                    .with_correlation(&correlation),
                ),
            );
        }
        let _ = stream.shutdown();
        return;
    }

    let Ok(reader_stream) = stream.try_clone() else {
        return;
    };
    if reader_stream
        .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
        .is_err()
    {
        return;
    }
    let mut reader = BufReader::new(reader_stream);

    let first = match read_frame(&mut reader) {
        Some(Ok(value)) => value,
        Some(Err(_)) => return,
        None => return,
    };

    let request: Request = match serde_json::from_value(first) {
        Ok(req) => req,
        Err(e) => {
            respond_and_close(
                &reader,
                ErrorResponse::new(
                    Value::from(0),
                    ErrorBody::new(
                        codes::INVALID_REQUEST,
                        &format!("malformed envelope: {e}"),
                        false,
                    ),
                ),
                &correlation,
            );
            return;
        }
    };

    if request.method != HANDSHAKE_METHOD {
        state.stats.rejected_unauth.fetch_add(1, Ordering::SeqCst);
        respond_and_close(
            &reader,
            ErrorResponse::new(
                request.id,
                ErrorBody::new(
                    codes::UNAUTHENTICATED,
                    "the first frame must be session.authenticate",
                    false,
                )
                .with_correlation(&correlation),
            ),
            &correlation,
        );
        return;
    }

    let presented = request
        .params
        .get("token")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    let outcome = {
        let store = match state.tokens.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        store.verify(&presented)
    };

    let rejection = match outcome {
        VerifyOutcome::Valid => None,
        VerifyOutcome::Expired => Some(ErrorBody::new(codes::TOKEN_EXPIRED, "token expired", false)),
        VerifyOutcome::Unknown => Some(ErrorBody::new(
            codes::UNAUTHENTICATED,
            "token not recognised",
            false,
        )),
    };

    if let Some(body) = rejection {
        state.stats.rejected_unauth.fetch_add(1, Ordering::SeqCst);
        eprintln!(
            "[maestro-ipc-spike] corr={correlation} decision=reject reason=token_rejected peer={}",
            peer.addr
        );
        respond_and_close(
            &reader,
            ErrorResponse::new(request.id, body.with_correlation(&correlation)),
            &correlation,
        );
        return;
    }

    state.stats.authenticated.fetch_add(1, Ordering::SeqCst);
    eprintln!(
        "[maestro-ipc-spike] corr={correlation} decision=accept peer={} pid={:?}",
        peer.addr, peer.pid
    );

    let writer = match stream.try_clone() {
        Ok(clone) => Arc::new(Mutex::new(clone)),
        Err(_) => return,
    };

    let session_id = format!("sess_{}", util::random_hex(8));
    let auth_result = json!({
        "authenticated": true,
        "session_id": session_id,
        "token_expires_at": state.token_expires_at,
        "transport": state.transport.as_str(),
    });
    if send_value(&writer, &SuccessResponse::new(request.id, auth_result)).is_err() {
        return;
    }

    if reader.get_ref().set_read_timeout(None).is_err() {
        return;
    }

    let alive = Arc::new(AtomicBool::new(true));
    loop {
        let frame = match read_frame(&mut reader) {
            Some(Ok(value)) => value,
            Some(Err(_)) => {
                let _ = send_value(
                    &writer,
                    &ErrorResponse::new(
                        Value::from(0),
                        ErrorBody::new(codes::INVALID_REQUEST, "malformed json frame", false),
                    ),
                );
                break;
            }
            None => break,
        };

        let Ok(req) = serde_json::from_value::<Request>(frame) else {
            let _ = send_value(
                &writer,
                &ErrorResponse::new(
                    Value::from(0),
                    ErrorBody::new(codes::INVALID_REQUEST, "malformed command envelope", false),
                ),
            );
            continue;
        };

        state.stats.commands.fetch_add(1, Ordering::SeqCst);
        let corr = correlation_id_for(&req);
        if let Dispatch::Shutdown = dispatch(&req, &state, &writer, &alive, &corr) {
            state.shutdown.store(true, Ordering::SeqCst);
            break;
        }
    }

    alive.store(false, Ordering::SeqCst);
    let _ = stream.shutdown();
}

enum Dispatch {
    Answered,
    Shutdown,
}

fn dispatch(
    req: &Request,
    state: &Arc<ServerState>,
    writer: &Arc<Mutex<Stream>>,
    alive: &Arc<AtomicBool>,
    correlation: &str,
) -> Dispatch {
    match req.method.as_str() {
        "system.getVersion" => {
            let _ = send_value(writer, &SuccessResponse::new(req.id.clone(), version_info()));
            Dispatch::Answered
        }
        "system.getStatus" => {
            let mut status = crate::rpc::system_status();
            let ttl_seconds = {
                let store = match state.tokens.lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
                store.ttl().as_secs()
            };
            if let Some(map) = status.as_object_mut() {
                map.insert("connections".to_string(), state.stats.snapshot());
                map.insert(
                    "latest_cursor".to_string(),
                    Value::from(state.events.latest_cursor()),
                );
                map.insert("token_ttl_seconds".to_string(), Value::from(ttl_seconds));
            }
            let _ = send_value(writer, &SuccessResponse::new(req.id.clone(), status));
            Dispatch::Answered
        }
        "event.replay" => {
            let after_cursor = req
                .params
                .get("after_cursor")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let limit = req
                .params
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(100)
                .clamp(1, 1000) as usize;
            let events: Vec<SpikeEvent> = state.events.after(after_cursor, limit);
            let next_cursor = events.last().map_or(after_cursor, |event| event.cursor);
            let result = json!({ "events": events, "next_cursor": next_cursor });
            let _ = send_value(writer, &SuccessResponse::new(req.id.clone(), result));
            Dispatch::Answered
        }
        "event.subscribe" => {
            let after_cursor = req
                .params
                .get("after_cursor")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let filter: Vec<String> = req
                .params
                .get("event_types")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(Value::as_str)
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let subscription_id = format!("sub_{}", util::random_hex(8));
            let result = json!({"subscription_id": subscription_id.clone(), "state": "active"});
            // Reply first, then start streaming: a client must never see an event frame
            // before the subscription acknowledgement it belongs to.
            let _ = send_value(writer, &SuccessResponse::new(req.id.clone(), result));
            spawn_subscriber(
                state.clone(),
                writer.clone(),
                alive.clone(),
                subscription_id,
                after_cursor,
                filter,
            );
            Dispatch::Answered
        }
        "system.shutdown" => {
            let _ = send_value(
                writer,
                &SuccessResponse::new(req.id.clone(), json!({"state": "shutting_down"})),
            );
            Dispatch::Shutdown
        }
        other => {
            let body = ErrorBody::new(
                codes::METHOD_NOT_FOUND,
                &format!("method '{other}' is not implemented by the I0.1 Spike"),
                false,
            )
            .with_correlation(correlation);
            let _ = send_value(writer, &ErrorResponse::new(req.id.clone(), body));
            Dispatch::Answered
        }
    }
}

fn spawn_subscriber(
    state: Arc<ServerState>,
    writer: Arc<Mutex<Stream>>,
    alive: Arc<AtomicBool>,
    subscription_id: String,
    after_cursor: i64,
    filter: Vec<String>,
) {
    thread::spawn(move || {
        let mut cursor = after_cursor;
        while alive.load(Ordering::SeqCst) && !state.shutdown.load(Ordering::SeqCst) {
            let batch = state.events.wait_after(cursor, Duration::from_millis(100));
            for event in batch {
                cursor = event.cursor;
                if !filter.is_empty() && !filter.contains(&event.event_type) {
                    continue;
                }
                let Ok(payload) = serde_json::to_value(&event) else {
                    continue;
                };
                if send_value(&writer, &Notification::event(payload)).is_err() {
                    return;
                }
                state.stats.event_deliveries.fetch_add(1, Ordering::SeqCst);
            }
        }
        eprintln!("[maestro-ipc-spike] corr=subscriber id={subscription_id} state=closed");
    });
}

fn correlation_id_for(req: &Request) -> String {
    format!("rpc-{}", req.id)
}

fn read_frame(reader: &mut BufReader<Stream>) -> Option<io::Result<Value>> {
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(0) => None,
        Ok(_) => {
            if line.len() > MAX_FRAME_BYTES {
                return Some(Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "frame exceeds maximum size",
                )));
            }
            let trimmed = line.trim_end();
            if trimmed.is_empty() {
                return Some(Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "empty frame",
                )));
            }
            Some(serde_json::from_str(trimmed).map_err(io::Error::other))
        }
        Err(e) => Some(Err(e)),
    }
}

fn send_value<T: Serialize>(writer: &Arc<Mutex<Stream>>, value: &T) -> io::Result<()> {
    let mut guard = match writer.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    write_frame(&mut guard, value)
}

fn write_frame<T: Serialize>(stream: &mut Stream, value: &T) -> io::Result<()> {
    let line = encode_frame(value).map_err(io::Error::other)?;
    stream.write_all(line.as_bytes())?;
    stream.flush()
}

fn respond_and_close(reader: &BufReader<Stream>, response: ErrorResponse, correlation: &str) {
    let mut writer = match reader.get_ref().try_clone() {
        Ok(stream) => stream,
        Err(_) => return,
    };
    let sent = write_frame(&mut writer, &response).is_ok();
    let _ = writer.shutdown();
    eprintln!("[maestro-ipc-spike] corr={correlation} decision=reject response_sent={sent}");
}
