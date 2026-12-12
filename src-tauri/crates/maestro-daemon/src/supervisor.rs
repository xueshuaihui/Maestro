//! Frozen supervisor seam for TASK-I1.1-017 (WP-B).
//!
//! TASK-I1.1-003 will implement single-instance locking, crash backoff/restart
//! and zombie reaping *behind* [`SupervisorApi`]. This module deliberately does
//! none of that: [`RealDaemonSupervisor`] only reads the daemon's real runtime
//! publication and speaks the real loopback JSON-RPC protocol used by
//! `<desktop exe> --daemon`. No pid, socket, token or health state is invented.
//!
//! This crate stays dependency-free (D-K7), so the small JSON reader below is
//! intentionally strict and private: it accepts only the shapes the contract
//! actually uses (objects, strings, non-negative integers, booleans, null).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Publication file name, mirrored from `desktop/src/runtime.rs`.
pub const RUNTIME_FILE: &str = "daemon.json";
/// Publication schema, mirrored from `desktop/src/runtime.rs`.
pub const RUNTIME_SCHEMA: &str = "maestro.daemon.runtime/1";
/// A heartbeat older than this is not evidence of a live daemon, mirrored from
/// `desktop/src/runtime.rs`. It is a threshold, never a substitute for a probe.
pub const HEARTBEAT_STALE_MS: u64 = 3_000;

const PROBE_TIMEOUT: Duration = Duration::from_millis(800);
const MAX_JSON_DEPTH: usize = 32;

/// One real observation, assembled only from the publication and the daemon's
/// own `system.getStatus` result. The field set is frozen for TASK-I1.1-003.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorSnapshot {
    pub instance_id: String,
    pub pid: u32,
    pub parent_pid: u32,
    pub heartbeat_seq: u64,
    pub heartbeat_at: String,
    pub started_at: String,
    pub uptime_ms: u64,
    pub reason: String,
    pub scan_state: String,
    pub daemon_state: String,
    pub correlation_id: String,
}

/// Decision tokens a supervisor implementation may return to its caller.
///
/// 017 does not implement the single-instance lock; it only freezes the
/// vocabulary so 003 can replace internals without changing desktop call sites.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InstanceDecision {
    Attach { instance_id: String },
    StartNew,
    AlreadyRunning { instance_id: String },
    Stale { instance_id: String },
    Unavailable { reason: String },
}

/// What the last publication says about a crash. `detected` is intentionally
/// conservative: only an expired heartbeat is reported as a crash candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashStatus {
    pub detected: bool,
    pub reason: String,
    pub instance_id: Option<String>,
    pub heartbeat_at: Option<String>,
    pub correlation_id: String,
}

/// The two contract shutdown modes. Start-Reconnect is *not* a fourth core
/// entry: callers combine `ForceAfterConfirmation` with the next getStatus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownMode {
    Graceful,
    ForceAfterConfirmation,
}

impl ShutdownMode {
    /// Wire spelling from `contracts/ipc.schema.json#$defs/ShutdownRequest`.
    pub fn as_wire(self) -> &'static str {
        match self {
            Self::Graceful => "graceful",
            Self::ForceAfterConfirmation => "force_after_confirmation",
        }
    }

    /// Parse a wire value without guessing: anything else is rejected.
    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "graceful" => Some(Self::Graceful),
            "force_after_confirmation" => Some(Self::ForceAfterConfirmation),
            _ => None,
        }
    }
}

/// Real reply to a shutdown request. All three values come from the daemon's
/// own result and the command correlation id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownOutcome {
    pub state: String,
    pub message: String,
    pub correlation_id: String,
}

/// Stable error vocabulary. `code` is safe to expose over IPC; `reason` never
/// carries a token, password or private reasoning content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorError {
    pub code: String,
    pub reason: String,
    pub retryable: bool,
    pub correlation_id: String,
}

impl fmt::Display for SupervisorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} ({})",
            self.code, self.reason, self.correlation_id
        )
    }
}

impl std::error::Error for SupervisorError {}

/// The three-entry seam. TASK-I1.1-003 may add methods additively but must not
/// change these signatures; desktop's bridge is compiled against this trait.
pub trait SupervisorApi: Send + Sync {
    /// Single-instance decision plus one real health snapshot.
    fn probe_instance(&self, correlation_id: &str) -> Result<SupervisorSnapshot, SupervisorError>;
    /// Read crash evidence from the real publication without respawning.
    fn read_crash_status(&self, correlation_id: &str) -> Result<CrashStatus, SupervisorError>;
    /// Forward `system.shutdown` in one of the two contractual modes.
    fn graceful_shutdown(
        &self,
        correlation_id: &str,
        mode: ShutdownMode,
    ) -> Result<ShutdownOutcome, SupervisorError>;
}

/// Baseline implementation: real publication file + real loopback JSON-RPC.
/// It owns no lock and performs no restart; 003 can replace its internals.
pub struct RealDaemonSupervisor {
    runtime_dir: PathBuf,
}

impl RealDaemonSupervisor {
    pub fn new(runtime_dir: impl Into<PathBuf>) -> Self {
        Self {
            runtime_dir: runtime_dir.into(),
        }
    }

    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }
}

#[derive(Debug, Clone)]
struct Publication {
    instance_id: String,
    pid: u32,
    parent_pid: u32,
    port: u16,
    token: String,
    started_at: String,
    heartbeat_seq: u64,
    heartbeat_at: String,
    updated_at_ms: u64,
    stopped: bool,
}

fn error(code: &str, reason: impl Into<String>, retryable: bool, cid: &str) -> SupervisorError {
    SupervisorError {
        code: code.to_string(),
        reason: reason.into(),
        retryable,
        correlation_id: cid.to_string(),
    }
}

fn validate_cid(cid: &str) -> Result<(), SupervisorError> {
    if (8..=128).contains(&cid.len()) {
        Ok(())
    } else {
        Err(error(
            "IPC_INVALID_ARGUMENT",
            "correlation_id must be 8..=128 characters",
            false,
            cid,
        ))
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

fn is_stale(publication: &Publication) -> bool {
    now_ms().saturating_sub(publication.updated_at_ms) > HEARTBEAT_STALE_MS
}

fn required_string(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<String, SupervisorError> {
    object
        .get(key)
        .and_then(Json::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            error(
                "PROTOCOL_ERROR",
                format!("result field {key} is not a string"),
                false,
                cid,
            )
        })
}

fn required_u64(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<u64, SupervisorError> {
    object.get(key).and_then(Json::as_u64).ok_or_else(|| {
        error(
            "PROTOCOL_ERROR",
            format!("result field {key} is not a non-negative integer"),
            false,
            cid,
        )
    })
}

fn publication_string(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<String, SupervisorError> {
    object
        .get(key)
        .and_then(Json::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            error(
                "RUNTIME_FILE_CORRUPT",
                format!("publication field {key} is not a string"),
                false,
                cid,
            )
        })
}

fn publication_u64(
    object: &BTreeMap<String, Json>,
    key: &str,
    cid: &str,
) -> Result<u64, SupervisorError> {
    object.get(key).and_then(Json::as_u64).ok_or_else(|| {
        error(
            "RUNTIME_FILE_CORRUPT",
            format!("publication field {key} is not a non-negative integer"),
            false,
            cid,
        )
    })
}

fn read_publication(dir: &Path, cid: &str) -> Result<Publication, SupervisorError> {
    let raw = fs::read_to_string(dir.join(RUNTIME_FILE)).map_err(|cause| match cause.kind() {
        std::io::ErrorKind::NotFound => error("NO_PUBLICATION", "no daemon publication", true, cid),
        _ => error(
            "RUNTIME_FILE_CORRUPT",
            "daemon publication cannot be read",
            false,
            cid,
        ),
    })?;
    let parsed = JsonParser::parse(&raw).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "daemon publication is not valid JSON",
            false,
            cid,
        )
    })?;
    let object = parsed.as_object().ok_or_else(|| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "daemon publication must be an object",
            false,
            cid,
        )
    })?;
    let schema = publication_string(object, "schema", cid)?;
    if schema != RUNTIME_SCHEMA {
        return Err(error(
            "RUNTIME_SCHEMA_UNSUPPORTED",
            "daemon publication schema is not supported",
            false,
            cid,
        ));
    }
    let pid = u32::try_from(publication_u64(object, "pid", cid)?).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "publication pid exceeds u32",
            false,
            cid,
        )
    })?;
    let parent_pid = u32::try_from(publication_u64(object, "parent_pid", cid)?).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "publication parent_pid exceeds u32",
            false,
            cid,
        )
    })?;
    let port = u16::try_from(publication_u64(object, "port", cid)?).map_err(|_| {
        error(
            "RUNTIME_FILE_CORRUPT",
            "publication port exceeds u16",
            false,
            cid,
        )
    })?;
    let stopped = object
        .get("stopped")
        .and_then(Json::as_bool)
        .ok_or_else(|| {
            error(
                "RUNTIME_FILE_CORRUPT",
                "publication stopped flag is not a boolean",
                false,
                cid,
            )
        })?;
    Ok(Publication {
        instance_id: publication_string(object, "instance_id", cid)?,
        pid,
        parent_pid,
        port,
        // The token is read only to authenticate the real loopback frame. It is
        // never returned, logged, or included in an error message.
        token: publication_string(object, "token", cid)?,
        started_at: publication_string(object, "started_at", cid)?,
        heartbeat_seq: publication_u64(object, "heartbeat_seq", cid)?,
        heartbeat_at: publication_string(object, "heartbeat_at", cid)?,
        updated_at_ms: publication_u64(object, "updated_at_ms", cid)?,
        stopped,
    })
}

fn already_stopped(reason: &str, cid: &str) -> ShutdownOutcome {
    ShutdownOutcome {
        state: "ALREADY_STOPPED".to_string(),
        message: format!("daemon is not running ({reason})"),
        correlation_id: cid.to_string(),
    }
}

impl RealDaemonSupervisor {
    /// One strict JSON-RPC frame over the daemon's real loopback channel.
    fn call_loopback(
        &self,
        cid: &str,
        method: &str,
        mode: Option<ShutdownMode>,
    ) -> Result<BTreeMap<String, Json>, SupervisorError> {
        validate_cid(cid)?;
        let publication = read_publication(&self.runtime_dir, cid)?;
        let params = match mode {
            None => "{}".to_string(),
            Some(mode) => format!(
                "{{\"mode\":{},\"idempotency_key\":{}}}",
                quote(mode.as_wire()),
                quote(cid)
            ),
        };
        let frame = format!(
            "{{\"auth\":{},\"request\":{{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":{},\"params\":{}}}}}",
            quote(&publication.token),
            quote(cid),
            quote(method),
            params
        );

        let address = SocketAddr::from(([127, 0, 0, 1], publication.port));
        let stream = TcpStream::connect_timeout(&address, PROBE_TIMEOUT).map_err(|_| {
            error(
                "DAEMON_UNREACHABLE",
                "loopback daemon did not accept the connection",
                true,
                cid,
            )
        })?;
        let _ = stream.set_read_timeout(Some(PROBE_TIMEOUT));
        let _ = stream.set_write_timeout(Some(PROBE_TIMEOUT));
        let mut writer = stream.try_clone().map_err(|_| {
            error(
                "DAEMON_UNREACHABLE",
                "loopback channel could not be cloned",
                true,
                cid,
            )
        })?;
        let mut reader = BufReader::new(stream);
        let mut payload = frame;
        payload.push('\n');
        writer
            .write_all(payload.as_bytes())
            .and_then(|()| writer.flush())
            .map_err(|_| {
                error(
                    "DAEMON_UNREACHABLE",
                    "loopback daemon did not accept the frame",
                    true,
                    cid,
                )
            })?;
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => {
                return Err(error(
                    "DAEMON_UNREACHABLE",
                    "loopback daemon closed or timed out",
                    true,
                    cid,
                ))
            }
            Ok(_) => {}
        }
        let shell = JsonParser::parse(line.trim_end_matches(['\r', '\n'])).map_err(|_| {
            error(
                "PROTOCOL_ERROR",
                "loopback response is not valid JSON",
                false,
                cid,
            )
        })?;
        let response = shell
            .get("response")
            .and_then(Json::as_object)
            .ok_or_else(|| {
                error(
                    "PROTOCOL_ERROR",
                    "loopback response carries no response object",
                    false,
                    cid,
                )
            })?;
        if response.get("jsonrpc").and_then(Json::as_str) != Some("2.0")
            || response.get("id").and_then(Json::as_str) != Some(cid)
        {
            return Err(error(
                "PROTOCOL_ERROR",
                "loopback response envelope does not match the request",
                false,
                cid,
            ));
        }
        let has_result = response.contains_key("result");
        let has_error = response.contains_key("error");
        if has_result == has_error {
            return Err(error(
                "PROTOCOL_ERROR",
                "loopback response must carry exactly one of result and error",
                false,
                cid,
            ));
        }
        if has_error {
            let failure = response
                .get("error")
                .and_then(Json::as_object)
                .ok_or_else(|| {
                    error(
                        "PROTOCOL_ERROR",
                        "loopback error is not an object",
                        false,
                        cid,
                    )
                })?;
            let code = failure
                .get("code")
                .and_then(Json::as_str)
                .unwrap_or("IPC_ERROR")
                .to_string();
            let reason = failure
                .get("message")
                .and_then(Json::as_str)
                .unwrap_or("daemon rejected the call")
                .to_string();
            let retryable = failure
                .get("retryable")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            return Err(SupervisorError {
                code,
                reason,
                retryable,
                correlation_id: cid.to_string(),
            });
        }
        response
            .get("result")
            .and_then(Json::as_object)
            .cloned()
            .ok_or_else(|| {
                error(
                    "PROTOCOL_ERROR",
                    "loopback result is not an object",
                    false,
                    cid,
                )
            })
    }
}

impl SupervisorApi for RealDaemonSupervisor {
    fn probe_instance(&self, cid: &str) -> Result<SupervisorSnapshot, SupervisorError> {
        validate_cid(cid)?;
        let publication = read_publication(&self.runtime_dir, cid)?;
        if publication.stopped {
            return Err(error("ALREADY_STOPPED", "shutdown_completed", false, cid));
        }
        if is_stale(&publication) {
            return Err(error(
                "STALE_HEARTBEAT",
                "heartbeat is older than the stale threshold",
                true,
                cid,
            ));
        }
        let result = self.call_loopback(cid, "system.getStatus", None)?;
        // Cross-check the two real sources. A mismatch means we cannot claim a
        // coherent instance, so fail closed instead of merging invented fields.
        if let Some(instance_id) = result.get("instance_id").and_then(Json::as_str) {
            if instance_id != publication.instance_id {
                return Err(error(
                    "IDENTITY_MISMATCH",
                    "publication and getStatus disagree on instance_id",
                    false,
                    cid,
                ));
            }
        }
        if let Some(pid) = result.get("pid").and_then(Json::as_u64) {
            if pid != publication.pid as u64 {
                return Err(error(
                    "IDENTITY_MISMATCH",
                    "publication and getStatus disagree on pid",
                    false,
                    cid,
                ));
            }
        }
        Ok(SupervisorSnapshot {
            instance_id: publication.instance_id,
            pid: publication.pid,
            parent_pid: publication.parent_pid,
            heartbeat_seq: publication.heartbeat_seq,
            heartbeat_at: publication.heartbeat_at,
            started_at: publication.started_at,
            uptime_ms: required_u64(&result, "uptime_ms", cid)?,
            reason: required_string(&result, "reason", cid)?,
            scan_state: required_string(&result, "scan_state", cid)?,
            daemon_state: required_string(&result, "daemon_state", cid)?,
            correlation_id: cid.to_string(),
        })
    }

    fn read_crash_status(&self, cid: &str) -> Result<CrashStatus, SupervisorError> {
        validate_cid(cid)?;
        let publication = match read_publication(&self.runtime_dir, cid) {
            Ok(publication) => publication,
            Err(failure) if failure.code == "NO_PUBLICATION" => {
                return Ok(CrashStatus {
                    detected: false,
                    reason: "no_runtime_file".to_string(),
                    instance_id: None,
                    heartbeat_at: None,
                    correlation_id: cid.to_string(),
                })
            }
            Err(failure) => return Err(failure),
        };
        let (detected, reason) = if publication.stopped {
            (false, "shutdown_completed")
        } else if is_stale(&publication) {
            (true, "heartbeat_stale")
        } else {
            (false, "ok")
        };
        Ok(CrashStatus {
            detected,
            reason: reason.to_string(),
            instance_id: Some(publication.instance_id),
            heartbeat_at: Some(publication.heartbeat_at),
            correlation_id: cid.to_string(),
        })
    }

    fn graceful_shutdown(
        &self,
        cid: &str,
        mode: ShutdownMode,
    ) -> Result<ShutdownOutcome, SupervisorError> {
        validate_cid(cid)?;
        let publication = match read_publication(&self.runtime_dir, cid) {
            Ok(publication) => publication,
            Err(failure) if failure.code == "NO_PUBLICATION" => {
                return Ok(already_stopped("no_runtime_file", cid))
            }
            Err(failure) => return Err(failure),
        };
        let reason = if publication.stopped {
            Some("shutdown_completed")
        } else if is_stale(&publication) {
            Some("heartbeat_stale")
        } else {
            None
        };
        if let Some(reason) = reason {
            return Ok(already_stopped(reason, cid));
        }
        let result = match self.call_loopback(cid, "system.shutdown", Some(mode)) {
            Ok(result) => result,
            // A process that cannot answer is already gone; never claim a
            // second exit. Publication cleanup stays in desktop's client.rs.
            Err(failure) if failure.code == "DAEMON_UNREACHABLE" => {
                return Ok(already_stopped("daemon_unreachable", cid))
            }
            Err(failure) => return Err(failure),
        };
        Ok(ShutdownOutcome {
            state: required_string(&result, "state", cid)?,
            message: required_string(&result, "message", cid)?,
            correlation_id: cid.to_string(),
        })
    }
}

// ---------------------------------------------------------------------------
// Minimal strict JSON reader. No external crate; no float/negative numbers,
// because every numeric contract field here is a non-negative integer.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(u64),
    Str(String),
    Obj(BTreeMap<String, Json>),
    Arr(Vec<Json>),
}

impl Json {
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(value) => Some(value),
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Num(value) => Some(*value),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Self::Obj(value) => Some(value),
            _ => None,
        }
    }

    fn get(&self, key: &str) -> Option<&Json> {
        self.as_object().and_then(|object| object.get(key))
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> JsonParser<'a> {
    fn parse(input: &'a str) -> Result<Json, String> {
        let mut parser = Self {
            bytes: input.as_bytes(),
            position: 0,
        };
        parser.whitespace();
        let value = parser.value(0)?;
        parser.whitespace();
        if parser.position != parser.bytes.len() {
            return Err("trailing JSON data".to_string());
        }
        Ok(value)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    fn next(&mut self) -> Result<u8, String> {
        let byte = self
            .peek()
            .ok_or_else(|| "unexpected end of JSON".to_string())?;
        self.position += 1;
        Ok(byte)
    }

    fn whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.position += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.next()? == byte {
            Ok(())
        } else {
            Err(format!("expected JSON byte {byte}"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_JSON_DEPTH {
            return Err("JSON nesting too deep".to_string());
        }
        self.whitespace();
        match self.peek() {
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => {
                self.expect(b'"')?;
                Ok(Json::Str(self.string()?))
            }
            Some(b't') => {
                self.literal(b"true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.literal(b"false")?;
                Ok(Json::Bool(false))
            }
            Some(b'n') => {
                self.literal(b"null")?;
                Ok(Json::Null)
            }
            Some(b'0'..=b'9') => self.number(),
            _ => Err("unsupported JSON value".to_string()),
        }
    }

    fn literal(&mut self, expected: &[u8]) -> Result<(), String> {
        for byte in expected {
            if self.next()? != *byte {
                return Err("invalid JSON literal".to_string());
            }
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.position;
        let first = self.next()?;
        if first == b'0' && matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err("leading zero in JSON number".to_string());
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.position += 1;
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E' | b'-' | b'+')) {
            return Err("non-integer JSON number".to_string());
        }
        let text = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| "invalid JSON number".to_string())?;
        text.parse::<u64>()
            .map(Json::Num)
            .map_err(|_| "JSON number exceeds u64".to_string())
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.expect(b'{')?;
        self.whitespace();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(Json::Obj(map));
        }
        loop {
            self.whitespace();
            if self.next()? != b'"' {
                return Err("object key must be a string".to_string());
            }
            let key = self.string()?;
            self.whitespace();
            self.expect(b':')?;
            let value = self.value(depth)?;
            map.insert(key, value);
            self.whitespace();
            match self.next()? {
                b',' => continue,
                b'}' => return Ok(Json::Obj(map)),
                _ => return Err("unterminated JSON object".to_string()),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, String> {
        self.expect(b'[')?;
        self.whitespace();
        let mut values = Vec::new();
        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Json::Arr(values));
        }
        loop {
            values.push(self.value(depth)?);
            self.whitespace();
            match self.next()? {
                b',' => continue,
                b']' => return Ok(Json::Arr(values)),
                _ => return Err("unterminated JSON array".to_string()),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut value = 0u32;
        for _ in 0..4 {
            let byte = self.next()?;
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a') + 10,
                b'A'..=b'F' => u32::from(byte - b'A') + 10,
                _ => return Err("invalid JSON unicode escape".to_string()),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn string(&mut self) -> Result<String, String> {
        // The opening quote has already been consumed by the caller.
        let mut output = String::new();
        loop {
            let byte = self.next()?;
            match byte {
                b'"' => return Ok(output),
                b'\\' => {
                    let escape = self.next()?;
                    match escape {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            let codepoint = if (0xd800..=0xdbff).contains(&first) {
                                if self.next()? != b'\\' || self.next()? != b'u' {
                                    return Err("missing low surrogate".to_string());
                                }
                                let second = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&second) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00)
                            } else {
                                first
                            };
                            let character = char::from_u32(codepoint)
                                .ok_or_else(|| "invalid unicode codepoint".to_string())?;
                            output.push(character);
                        }
                        _ => return Err("invalid JSON escape".to_string()),
                    }
                }
                0x00..=0x1f => return Err("unescaped control character in JSON string".to_string()),
                0x20..=0x7f => output.push(byte as char),
                _ => {
                    let width = if byte & 0xe0 == 0xc0 {
                        2
                    } else if byte & 0xf0 == 0xe0 {
                        3
                    } else if byte & 0xf8 == 0xf0 {
                        4
                    } else {
                        return Err("invalid UTF-8 lead byte".to_string());
                    };
                    let mut buffer = [0u8; 4];
                    buffer[0] = byte;
                    for slot in buffer.iter_mut().take(width).skip(1) {
                        *slot = self.next()?;
                    }
                    let text = std::str::from_utf8(&buffer[..width])
                        .map_err(|_| "invalid UTF-8 in JSON string".to_string())?;
                    output.push_str(text);
                }
            }
        }
    }
}

/// JSON string literal, used only to build the outbound transport shell.
fn quote(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\u{0008}' => output.push_str("\\b"),
            '\u{000c}' => output.push_str("\\f"),
            control if control < '\u{0020}' => {
                output.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => output.push(other),
        }
    }
    output.push('"');
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::Instant;

    struct Loopback {
        port: u16,
        requests: Arc<AtomicUsize>,
        thread: Option<JoinHandle<()>>,
    }

    impl Loopback {
        /// A real loopback listener speaking the contract transport shell.
        fn spawn(responses: &[&str]) -> Self {
            let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
            let port = listener.local_addr().expect("local_addr").port();
            // A bounded accept loop lets tests join this thread even when a
            // negative case deliberately produces no request at all.
            listener
                .set_nonblocking(true)
                .expect("nonblocking loopback listener");
            let responses: Vec<String> = responses.iter().map(|text| (*text).to_string()).collect();
            let requests = Arc::new(AtomicUsize::new(0));
            let counter = Arc::clone(&requests);
            let thread = thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(3);
                for response in responses {
                    let mut stream = loop {
                        match listener.accept() {
                            Ok((stream, _)) => break stream,
                            Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock => {
                                if Instant::now() >= deadline {
                                    return;
                                }
                                thread::sleep(Duration::from_millis(20));
                            }
                            Err(_) => return,
                        }
                    };
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut request = String::new();
                    let _ = BufReader::new(&stream).read_line(&mut request);
                    counter.fetch_add(1, Ordering::SeqCst);
                    let id = JsonParser::parse(request.trim_end_matches(['\r', '\n']))
                        .ok()
                        .and_then(|shell| {
                            shell.get("request")?.get("id")?.as_str().map(str::to_owned)
                        })
                        .unwrap_or_else(|| "cid-loopback-0001".to_string());
                    let mut payload = format!(
                        "{{\"auth\":\"loopback\",\"response\":{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}}}",
                        quote(&id), response
                    );
                    payload.push('\n');
                    if stream.write_all(payload.as_bytes()).is_err() {
                        return;
                    }
                    let _ = stream.flush();
                }
            });
            Self {
                port,
                requests,
                thread: Some(thread),
            }
        }

        fn count(&self) -> usize {
            self.requests.load(Ordering::SeqCst)
        }

        fn stop(&mut self) {
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    const STATUS_RESULT: &str = r#"{"daemon_state":"RUNNING","db_state":"READY","active_runs":0,"scan_state":"NOT_RUN","reason":"ok","instance_id":"PLACEHOLDER","pid":0,"uptime_ms":1234,"heartbeat_seq":9,"heartbeat_at":"2026-12-12T00:00:09Z","contract_version":"1.6.0"}"#;

    struct PublicationSpec {
        port: u16,
        fresh: bool,
        stopped: bool,
        instance_id: &'static str,
    }

    fn publish(dir: &Path, spec: PublicationSpec) -> (String, u32) {
        fs::create_dir_all(dir).expect("mkdir runtime");
        let pid = std::process::id();
        let updated_at_ms = if spec.fresh {
            now_ms()
        } else {
            now_ms().saturating_sub(10_000)
        };
        let raw = format!(
            concat!(
                "{{\"schema\":{},\"instance_id\":{},\"pid\":{},\"parent_pid\":{},\"session_id\":\"sess-test\",",
                "\"port\":{},\"token\":\"t0ken-literal\",\"started_at\":\"2026-12-12T00:00:00Z\",",
                "\"heartbeat_seq\":9,\"heartbeat_at\":\"2026-12-12T00:00:09Z\",",
                "\"updated_at_ms\":{},\"last_idempotency_key\":null,\"stopped\":{}}}"
            ),
            quote(RUNTIME_SCHEMA),
            quote(spec.instance_id),
            pid,
            pid.saturating_sub(1),
            spec.port,
            updated_at_ms,
            spec.stopped,
        );
        fs::write(dir.join(RUNTIME_FILE), raw).expect("write publication");
        (spec.instance_id.to_string(), pid)
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-017-supervisor-{tag}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn status_response(instance_id: &str, pid: u32) -> String {
        STATUS_RESULT
            .replace("PLACEHOLDER", instance_id)
            .replace("\"pid\":0", &format!("\"pid\":{pid}"))
    }

    fn supervisor(dir: &Path) -> RealDaemonSupervisor {
        RealDaemonSupervisor::new(dir.to_path_buf())
    }

    #[test]
    fn tc025_probe_reads_real_publication_and_real_jsonrpc_fields() {
        let dir = temp_dir("probe");
        let mut loopback =
            Loopback::spawn(&[&status_response("inst-017-probe", std::process::id())]);
        let (instance_id, pid) = publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-017-probe",
            },
        );
        let snapshot = supervisor(&dir)
            .probe_instance("cid-017-probe-00000001")
            .expect("real probe must succeed");
        assert_eq!(snapshot.instance_id, instance_id);
        assert_eq!(snapshot.pid, pid);
        assert_eq!(snapshot.pid, std::process::id());
        assert_eq!(snapshot.parent_pid, pid.saturating_sub(1));
        assert_eq!(snapshot.heartbeat_seq, 9);
        assert_eq!(snapshot.heartbeat_at, "2026-12-12T00:00:09Z");
        assert_eq!(snapshot.started_at, "2026-12-12T00:00:00Z");
        assert_eq!(snapshot.uptime_ms, 1234); // from the real getStatus frame
        assert_eq!(snapshot.reason, "ok"); // from the real getStatus frame
        assert_eq!(snapshot.scan_state, "NOT_RUN"); // from the real frame
        assert_eq!(snapshot.daemon_state, "RUNNING");
        assert_eq!(snapshot.correlation_id, "cid-017-probe-00000001");
        assert_eq!(loopback.count(), 1, "one real JSON-RPC round trip");
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_missing_and_corrupt_publications_fail_closed() {
        let dir = temp_dir("absent");
        let failure = supervisor(&dir)
            .probe_instance("cid-017-absent-00000001")
            .expect_err("no publication must be rejected");
        assert_eq!(failure.code, "NO_PUBLICATION");
        assert_eq!(failure.correlation_id, "cid-017-absent-00000001");

        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join(RUNTIME_FILE), b"{ not json").expect("corrupt");
        let failure = supervisor(&dir)
            .probe_instance("cid-017-corrupt-0000001")
            .expect_err("corrupt publication must be rejected");
        assert_eq!(failure.code, "RUNTIME_FILE_CORRUPT");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_stale_publication_is_never_reported_healthy() {
        let dir = temp_dir("stale");
        let mut loopback =
            Loopback::spawn(&[&status_response("inst-017-stale", std::process::id())]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: false,
                stopped: false,
                instance_id: "inst-017-stale",
            },
        );
        let failure = supervisor(&dir)
            .probe_instance("cid-017-stale-00000001")
            .expect_err("stale publication must not become a health snapshot");
        assert_eq!(failure.code, "STALE_HEARTBEAT");
        let crash = supervisor(&dir)
            .read_crash_status("cid-017-stale-00000002")
            .expect("crash status read");
        assert!(crash.detected);
        assert_eq!(crash.reason, "heartbeat_stale");
        // No probe was attempted against a publication we know is stale.
        assert_eq!(loopback.count(), 0);
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_unreachable_daemon_is_not_constant_health() {
        let dir = temp_dir("unreachable");
        publish(
            &dir,
            PublicationSpec {
                port: 1, // no listener in this suite
                fresh: true,
                stopped: false,
                instance_id: "inst-017-unreachable",
            },
        );
        let failure = supervisor(&dir)
            .probe_instance("cid-017-unreachable-0001")
            .expect_err("dead socket must be rejected");
        assert_eq!(failure.code, "DAEMON_UNREACHABLE");
        assert!(failure.retryable);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc106_repeated_shutdown_is_idempotent_and_stable() {
        let dir = temp_dir("shutdown");
        let stopped = r#"{"state":"STOPPED","message":"daemon stopped by system.shutdown"}"#;
        let duplicate = r#"{"state":"SHUTDOWN_ACCEPTED","message":"shutdown already accepted"}"#;
        let mut loopback = Loopback::spawn(&[stopped, duplicate]);
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: false,
                instance_id: "inst-017-shutdown",
            },
        );
        let supervisor = supervisor(&dir);
        let first = supervisor
            .graceful_shutdown("cid-017-shutdown-00001", ShutdownMode::Graceful)
            .expect("first shutdown");
        assert_eq!(first.state, "STOPPED");
        assert_eq!(first.correlation_id, "cid-017-shutdown-00001");
        // Real --daemon publishes stopped=true after the first call. The second
        // call reads that publication and must not produce another exit.
        publish(
            &dir,
            PublicationSpec {
                port: loopback.port,
                fresh: true,
                stopped: true,
                instance_id: "inst-017-shutdown",
            },
        );
        let second = supervisor
            .graceful_shutdown("cid-017-shutdown-00002", ShutdownMode::Graceful)
            .expect("second shutdown is idempotent");
        assert_eq!(second.state, "ALREADY_STOPPED");
        assert_eq!(second.correlation_id, "cid-017-shutdown-00002");
        assert_eq!(loopback.count(), 1);
        loopback.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tc043_shutdown_mode_codes_do_not_drift() {
        assert_eq!(ShutdownMode::Graceful.as_wire(), "graceful");
        assert_eq!(
            ShutdownMode::ForceAfterConfirmation.as_wire(),
            "force_after_confirmation"
        );
        assert_eq!(
            ShutdownMode::from_wire("graceful"),
            Some(ShutdownMode::Graceful)
        );
        assert_eq!(
            ShutdownMode::from_wire("force_after_confirmation"),
            Some(ShutdownMode::ForceAfterConfirmation)
        );
        assert_eq!(ShutdownMode::from_wire("force"), None);
    }

    #[test]
    fn trait_object_accepts_an_alternative_implementation() {
        struct Alternative;
        impl SupervisorApi for Alternative {
            fn probe_instance(&self, cid: &str) -> Result<SupervisorSnapshot, SupervisorError> {
                Ok(SupervisorSnapshot {
                    instance_id: "inst-other".to_string(),
                    pid: 1,
                    parent_pid: 1,
                    heartbeat_seq: 1,
                    heartbeat_at: "2026-12-12T00:00:01Z".to_string(),
                    started_at: "2026-12-12T00:00:00Z".to_string(),
                    uptime_ms: 1,
                    reason: "ok".to_string(),
                    scan_state: "NOT_RUN".to_string(),
                    daemon_state: "RUNNING".to_string(),
                    correlation_id: cid.to_string(),
                })
            }
            fn read_crash_status(&self, cid: &str) -> Result<CrashStatus, SupervisorError> {
                Ok(CrashStatus {
                    detected: false,
                    reason: "ok".to_string(),
                    instance_id: None,
                    heartbeat_at: None,
                    correlation_id: cid.to_string(),
                })
            }
            fn graceful_shutdown(
                &self,
                cid: &str,
                _mode: ShutdownMode,
            ) -> Result<ShutdownOutcome, SupervisorError> {
                Ok(already_stopped("shutdown_completed", cid))
            }
        }
        fn use_api(api: &dyn SupervisorApi, cid: &str) -> String {
            let snapshot = api.probe_instance(cid).expect("probe");
            assert!(!api.read_crash_status(cid).expect("crash").detected);
            assert_eq!(
                api.graceful_shutdown(cid, ShutdownMode::ForceAfterConfirmation)
                    .expect("shutdown")
                    .state,
                "ALREADY_STOPPED"
            );
            snapshot.instance_id
        }
        assert_eq!(
            use_api(&Alternative, "cid-017-trait-00000001"),
            "inst-other"
        );
    }
}
