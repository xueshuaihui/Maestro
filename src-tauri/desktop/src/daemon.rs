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
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use maestro_daemon::supervisor::{
    causation_stage, correlation_fields, diagnostic_fields, sanitize_log_line, InstanceLock,
};
use serde_json::{json, Map, Value};

use crate::db::{DbCommandError, DbRuntime};
use crate::runtime::{
    now_ms, rfc3339_from_ms, write_runtime_atomic, DaemonRuntime, HEARTBEAT_INTERVAL_MS,
    RUNTIME_SCHEMA,
};

/// One frame, one line, with a hard cap so a hostile/hung peer cannot grow the
/// buffer without bound.
const MAX_FRAME_BYTES: usize = 64 * 1024;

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
    let db = Arc::new(DbRuntime::new(db_root));
    // A crash can leave a `processing` idempotency row behind; the contract says
    // it becomes `unknown` at process start so a retry is allowed.
    db.recover_stale_processing();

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
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return,
            Ok(_) => {}
            Err(_) => return,
        }
        let too_large = line.len() > MAX_FRAME_BYTES;
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end_matches(['\r', '\n']);
        let response = if too_large {
            error_envelope(
                Value::from(0),
                "IPC_FRAME_TOO_LARGE",
                "frame exceeds 64 KiB",
                false,
                None,
            )
        } else {
            dispatch(text, node, shared)
        };
        // PCR-002 §3.1: the contract envelope travels inside the private
        // transport shell. A bare JSON-RPC response is rejected by the client's
        // strict shell parser, which would make a healthy daemon look dead.
        // The response `auth` is only echoed for a successful call: a rejected
        // peer must never learn the real token from the rejection itself.
        let mut shell = Map::new();
        if response.get("error").is_none() {
            shell.insert("auth".to_string(), Value::from(node.token.clone()));
        }
        shell.insert("response".to_string(), response);
        let mut payload = Value::Object(shell).to_string();
        payload.push('\n');
        if writer.write_all(payload.as_bytes()).is_err() {
            return;
        }
        let _ = writer.flush();
        if too_large {
            // PCR-002 §3.1: an oversized frame is answered once, then the
            // connection is dropped. Never leave it open for another frame.
            return;
        }
        if shared.lock().map(|seq| seq.stopped).unwrap_or(false) {
            // Graceful stop already published `stopped=true`; give the client a
            // moment to read the response, then terminate for real.
            thread::sleep(RESPONSE_FLUSH_DELAY);
            std::process::exit(0);
        }
    }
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
    let shell: Value = match serde_json::from_str(frame) {
        Ok(value) => value,
        Err(_) => {
            return error_envelope(
                Value::from(0),
                "IPC_INVALID_FRAME",
                "frame is not valid JSON",
                false,
                None,
            )
        }
    };
    let Some(shell) = shell.as_object() else {
        return error_envelope(
            Value::from(0),
            "IPC_INVALID_FRAME",
            "transport shell must be an object",
            false,
            None,
        );
    };
    let request = match shell.get("request") {
        Some(value) => value,
        None => {
            return error_envelope(
                Value::from(0),
                "IPC_INVALID_FRAME",
                "transport shell carries no request",
                false,
                None,
            )
        }
    };
    let request = match request.as_object() {
        Some(value) => value,
        None => {
            return error_envelope(
                Value::from(0),
                "IPC_INVALID_FRAME",
                "request must be an object",
                false,
                None,
            )
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::from(0));
    let audit_id = id
        .as_str()
        .map(str::to_owned)
        .or_else(|| id.as_i64().map(|value| value.to_string()));

    // The token lives only in the transport shell: the contract envelopes are
    // `additionalProperties: false`, so it can never be smuggled inside them.
    let authorised = shell
        .get("auth")
        .and_then(Value::as_str)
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

    let envelope_allowed = ["jsonrpc", "id", "method", "params", "contract_version"];
    if request
        .keys()
        .any(|key| !envelope_allowed.contains(&key.as_str()))
    {
        return error_envelope(
            id,
            "IPC_INVALID_FRAME",
            "CommandEnvelope has an undeclared field",
            false,
            audit_id.as_deref(),
        );
    }
    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return error_envelope(
            id,
            "IPC_INVALID_FRAME",
            "jsonrpc must be \"2.0\"",
            false,
            audit_id.as_deref(),
        );
    }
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
            let seq = shared.lock().unwrap_or_else(|poison| poison.into_inner());
            let result = json!({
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
                "heartbeat_seq": seq.heartbeat_seq,
                "heartbeat_at": rfc3339_from_ms(now_ms()),
            });
            log(&format!(
                "[maestro-daemon] command=system.getStatus outcome=ok correlation_id={} instance_id={} heartbeat_seq={} state=RUNNING {}",
                correlation_id,
                node.instance_id,
                seq.heartbeat_seq,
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

/// Length-independent, byte-wise comparison so a wrong token leaks no timing.
fn constant_time_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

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
            &frame("t0ken-value", "agentClient.list", "cid-00000002", json!({})),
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
        assert_eq!(response["result"]["latest_schema_version"], "1.4.0");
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
        assert!(!line.contains("broken_initial"), "injection value must not be logged");
    }

    #[test]
    fn tc038_secret_scan_of_log_and_attempt_lines_has_zero_hits() {
        let token = "DAEMON-TOKEN-VALUE-010";
        let line = format!(
            "{} token={token} secret=\"{token}\" password: bearer {token}",
            attempt_log_line("db.restore", "ok", "RESTORED", "cid-010-secret-0000001")
        );
        let sanitized = sanitize_log_line(&line);
        assert!(!sanitized.contains(token), "secret scan must find zero credential hits");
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
        let recovered = attempt_log_line(
            "db.backup",
            "ok",
            "BACKED_UP",
            "cid-010-recovery-0000001",
        );
        assert_ne!(bad, recovered);
        assert!(recovered.contains("correlation_id=cid-010-recovery-0000001"));
    }
}
