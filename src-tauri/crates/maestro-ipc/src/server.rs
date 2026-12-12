//! IPC server (gateway): loopback listener, one-shot token authentication and
//! the request/response shell loop for a single connection.
//!
//! The gateway is the host wiring point (ADR-0020 收敛路径): the shell, the
//! token comparison and the method allow-list live in this crate, so a host
//! cannot accidentally re-implement a second protocol. The fail-closed method
//! gate is [`crate::IpcMethod::parse`] — the same allow-list the scaffold
//! pins; the desktop daemon keeps its own (wider, contract-derived) dispatch
//! and consumes this crate's frame reading, JSON parsing, token comparison,
//! envelope validation and response encoding instead.

use std::io::BufReader;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Instant;

use crate::auth::constant_time_eq;
use crate::envelope;
use crate::json::Json;
use crate::shell::{self, FrameReadError};
use crate::IpcMethod;

/// Upper bound for echoing an attacker-controlled unknown `method` back in
/// the `IPC_UNKNOWN_METHOD` rejection. Without it a near-64 KiB method string
/// could push the response frame over the 64 KiB cap; 64 characters plus one
/// ellipsis marker keeps the echo short and boundary-safe on UTF-8.
const MAX_METHOD_ECHO_CHARS: usize = 64;
const ELLIPSIS: char = '…';

fn truncate_echo(text: &str) -> String {
    if text.chars().count() <= MAX_METHOD_ECHO_CHARS {
        return text.to_string();
    }
    let mut truncated: String = text.chars().take(MAX_METHOD_ECHO_CHARS).collect();
    truncated.push(ELLIPSIS);
    truncated
}

/// A bound loopback server on an ephemeral port.
#[derive(Debug)]
pub struct IpcServer {
    listener: TcpListener,
}

impl IpcServer {
    /// Bind `127.0.0.1` on an ephemeral port — never a routable interface.
    pub fn bind() -> std::io::Result<Self> {
        Ok(Self {
            listener: TcpListener::bind(("127.0.0.1", 0))?,
        })
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Accept one connection. The caller owns serving it (one call to
    /// [`serve_once`] per frame, or a loop).
    pub fn accept(&self) -> std::io::Result<TcpStream> {
        self.listener.accept().map(|(stream, _)| stream)
    }
}

/// What happened while serving one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServeOutcome {
    /// A response frame was written (success, RPC error or transport
    /// rejection); the connection may carry more frames.
    Responded,
    /// The frame exceeded the 64 KiB cap: the fixed rejection was written and
    /// the caller MUST drop the connection.
    FrameTooLarge,
    /// The peer closed (or half-closed) before a complete frame arrived.
    Eof,
    /// The absolute deadline expired. Timeouts are reported exactly and never
    /// disguised as a protocol error (and vice versa).
    Timeout,
    /// A socket IO error other than the timeout kinds.
    Io(std::io::ErrorKind),
}

/// Serve exactly one frame on `stream` under one absolute `deadline`.
///
/// Order of checks (fail-closed, and the rejection path reads no envelope
/// payload before authentication):
///
/// 1. frame read — 64 KiB cap, strict UTF-8;
/// 2. strict transport shell — exact field set, `auth` string, request object;
/// 3. token check — [`constant_time_eq`], rejection is always
///    `IPC_UNAUTHORIZED` and never echoes the real token;
/// 4. `CommandEnvelope` field-set + `jsonrpc` version;
/// 5. method allow-list via [`IpcMethod::parse`] (fail-closed);
/// 6. the host handler, which returns a complete response envelope.
///
/// `handler` receives the request `id`, the allow-listed method and the
/// request envelope; it returns the full `SuccessResponse`/`ErrorResponse`
/// envelope JSON.
pub fn serve_once<F>(stream: &TcpStream, token: &str, deadline: Instant, handler: F) -> ServeOutcome
where
    F: FnOnce(&Json, IpcMethod, &Json) -> Json,
{
    let remaining = || deadline.saturating_duration_since(Instant::now());
    let _ = stream.set_read_timeout(Some(remaining()));
    let _ = stream.set_write_timeout(Some(remaining()));
    let mut writer = match stream.try_clone() {
        Ok(writer) => writer,
        Err(error) => return ServeOutcome::Io(error.kind()),
    };
    let mut reader = BufReader::new(stream);

    let _ = reader.get_ref().set_read_timeout(Some(remaining()));
    let line = match shell::read_frame(&mut reader) {
        Ok(line) => line,
        Err(FrameReadError::Eof) => return ServeOutcome::Eof,
        Err(FrameReadError::Io(ref error)) if FrameReadError::is_timeout_kind(error.kind()) => {
            return ServeOutcome::Timeout
        }
        Err(FrameReadError::Io(error)) => return ServeOutcome::Io(error.kind()),
        Err(FrameReadError::TooLarge) => {
            let rejection = envelope::error_envelope(
                &Json::UInt(0),
                "IPC_FRAME_TOO_LARGE",
                "frame exceeds 64 KiB",
                false,
                None,
            );
            return write_response(
                &mut writer,
                deadline,
                token,
                &rejection,
                ServeOutcome::FrameTooLarge,
            );
        }
        Err(FrameReadError::InvalidUtf8) => {
            let rejection = envelope::error_envelope(
                &Json::UInt(0),
                "IPC_INVALID_FRAME",
                "frame is not valid JSON",
                false,
                None,
            );
            return write_response(
                &mut writer,
                deadline,
                token,
                &rejection,
                ServeOutcome::Responded,
            );
        }
    };
    if remaining().is_zero() {
        return ServeOutcome::Timeout;
    }

    let frame = match Json::parse(&line) {
        Ok(frame) => frame,
        Err(_) => return invalid_frame(&mut writer, deadline, token, TransportText::NotJson),
    };
    let shell = match shell::parse_request_shell(&frame) {
        Ok(shell) => shell,
        Err(_) => return invalid_frame(&mut writer, deadline, token, TransportText::Shell),
    };

    // Authentication comes before any envelope payload is read.
    let request_id = shell.request.get("id").cloned().unwrap_or(Json::UInt(0));
    if !constant_time_eq(shell.auth, token) {
        let rejection = envelope::error_envelope(
            &request_id,
            "IPC_UNAUTHORIZED",
            "transport token rejected",
            false,
            None,
        );
        return write_response(
            &mut writer,
            deadline,
            token,
            &rejection,
            ServeOutcome::Responded,
        );
    }

    if let Err(error) = envelope::validate_command_envelope(shell.request) {
        let text = match error {
            envelope::EnvelopeError::UndeclaredField => "CommandEnvelope has an undeclared field",
            envelope::EnvelopeError::JsonrpcVersion => "jsonrpc must be \"2.0\"",
            envelope::EnvelopeError::NotAnObject => "request must be an object",
            _ => "CommandEnvelope has an undeclared field",
        };
        let rejection =
            envelope::error_envelope(&request_id, "IPC_INVALID_FRAME", text, false, None);
        return write_response(
            &mut writer,
            deadline,
            token,
            &rejection,
            ServeOutcome::Responded,
        );
    }

    // The method allow-list is the single fail-closed source in this crate.
    let method_name = shell
        .request
        .get("method")
        .and_then(Json::as_str)
        .unwrap_or("");
    let method = match IpcMethod::parse(method_name) {
        Ok(method) => method,
        Err(_) => {
            let rejection = envelope::error_envelope(
                &request_id,
                "IPC_UNKNOWN_METHOD",
                &format!(
                    "method is not declared in contracts/commands.yaml: {}",
                    truncate_echo(method_name)
                ),
                false,
                None,
            );
            return write_response(
                &mut writer,
                deadline,
                token,
                &rejection,
                ServeOutcome::Responded,
            );
        }
    };

    let response = handler(&request_id, method, shell.request);
    write_response(
        &mut writer,
        deadline,
        token,
        &response,
        ServeOutcome::Responded,
    )
}

enum TransportText {
    NotJson,
    Shell,
}

fn invalid_frame(
    writer: &mut TcpStream,
    deadline: Instant,
    token: &str,
    text: TransportText,
) -> ServeOutcome {
    let message = match text {
        TransportText::NotJson => "frame is not valid JSON",
        TransportText::Shell => "transport shell must be an object",
    };
    let rejection =
        envelope::error_envelope(&Json::UInt(0), "IPC_INVALID_FRAME", message, false, None);
    write_response(writer, deadline, token, &rejection, ServeOutcome::Responded)
}

fn write_response(
    writer: &mut TcpStream,
    deadline: Instant,
    token: &str,
    response: &Json,
    outcome: ServeOutcome,
) -> ServeOutcome {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return ServeOutcome::Timeout;
    }
    let _ = writer.set_write_timeout(Some(remaining));
    let payload = match shell::encode_response_shell(token, response) {
        Ok(payload) => payload,
        Err(_) => return ServeOutcome::Io(std::io::ErrorKind::InvalidData),
    };
    let mut line = payload;
    line.push('\n');
    use std::io::Write;
    match writer
        .write_all(line.as_bytes())
        .and_then(|_| writer.flush())
    {
        Ok(()) => outcome,
        Err(error) if FrameReadError::is_timeout_kind(error.kind()) => ServeOutcome::Timeout,
        Err(error) => ServeOutcome::Io(error.kind()),
    }
}
