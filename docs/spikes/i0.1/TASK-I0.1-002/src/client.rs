//! Spike client: handshake, command calls, event subscription and cursor-based reconnect.

use std::io::{self, BufRead, BufReader, Write};
use std::time::Duration;

use serde_json::{json, Value};

use crate::rpc::{encode_frame, Request, CONTRACT_VERSION};
use crate::server::{HandshakeFile, HANDSHAKE_METHOD};
use crate::transport::{self, Stream, TransportKind};

/// Client-side failure.
#[derive(Debug)]
pub enum ClientError {
    Io(io::Error),
    /// Server replied with a JSON-RPC error.
    Rpc { code: String, message: String },
    Protocol(String),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "io: {e}"),
            Self::Rpc { code, message } => write!(f, "rpc {code}: {message}"),
            Self::Protocol(m) => write!(f, "protocol: {m}"),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<io::Error> for ClientError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Connected client with a monotonically increasing request id.
pub struct Client {
    stream: Stream,
    reader: BufReader<Stream>,
    next_id: i64,
}

impl Client {
    /// Connect to the endpoint advertised in the handshake file (no authentication yet).
    pub fn connect(handshake: &HandshakeFile) -> Result<Self, ClientError> {
        let kind = TransportKind::parse(&handshake.transport)
            .map_err(ClientError::Protocol)?;
        let stream = transport::connect(kind, &handshake.endpoint)?;
        let reader = BufReader::new(stream.try_clone()?);
        Ok(Self {
            stream,
            reader,
            next_id: 1,
        })
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<(), ClientError> {
        self.stream
            .set_read_timeout(timeout)
            .map_err(ClientError::Io)
    }

    /// Perform the Spike handshake and return the `result` object.
    pub fn authenticate(&mut self, token: &str) -> Result<Value, ClientError> {
        let id = self.take_id();
        let request = Request {
            jsonrpc: "2.0".to_string(),
            id: Value::from(id),
            method: HANDSHAKE_METHOD.to_string(),
            params: json!({"token": token, "contract_version": CONTRACT_VERSION}),
            contract_version: Some(CONTRACT_VERSION.to_string()),
        };
        self.send(&request)?;
        let response = self
            .read_frame()?
            .ok_or_else(|| ClientError::Protocol("connection closed during handshake".into()))?;
        self.unwrap_response(response)
    }

    /// Invoke a contract command and return its `result`.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, ClientError> {
        let id = self.take_id();
        let request = Request::new(id, method, params);
        self.send(&request)?;
        loop {
            let frame = self
                .read_frame()?
                .ok_or_else(|| ClientError::Protocol("connection closed before response".into()))?;
            if is_event_notification(&frame) {
                // Interleaved stream traffic must not be mistaken for the command response.
                continue;
            }
            if frame.get("id").and_then(Value::as_i64) != Some(id) {
                continue;
            }
            return self.unwrap_response(frame);
        }
    }

    /// Read the next raw frame (used by event-collecting tests).
    pub fn read_frame(&mut self) -> Result<Option<Value>, ClientError> {
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Ok(0) => Ok(None),
            Ok(_) => {
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    return Ok(None);
                }
                serde_json::from_str::<Value>(trimmed)
                    .map(Some)
                    .map_err(|e| ClientError::Protocol(e.to_string()))
            }
            Err(e) => Err(ClientError::Io(e)),
        }
    }

    /// Collect up to `max` event notifications after `after_cursor`, with a wall-clock bound.
    pub fn collect_events(
        &mut self,
        after_cursor: i64,
        max: usize,
        budget: Duration,
    ) -> Result<Vec<Value>, ClientError> {
        let deadline = std::time::Instant::now() + budget;
        let mut collected = Vec::new();
        while collected.len() < max {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            self.set_read_timeout(Some(remaining))?;
            match self.read_frame() {
                Ok(Some(frame)) => {
                    if let Some(event) = extract_event(&frame) {
                        if event
                            .get("cursor")
                            .and_then(Value::as_i64)
                            .is_some_and(|c| c > after_cursor)
                        {
                            collected.push(event);
                        }
                    }
                }
                Ok(None) => break,
                Err(ClientError::Io(e))
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    break
                }
                Err(e) => return Err(e),
            }
            if collected.len() >= max {
                break;
            }
        }
        Ok(collected)
    }

    fn take_id(&mut self) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn send(&mut self, request: &Request) -> Result<(), ClientError> {
        let line = encode_frame(request).map_err(|e| ClientError::Protocol(e.to_string()))?;
        self.stream.write_all(line.as_bytes())?;
        self.stream.flush()?;
        Ok(())
    }

    fn unwrap_response(&self, frame: Value) -> Result<Value, ClientError> {
        if let Some(error) = frame.get("error") {
            let code = error
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("UNKNOWN")
                .to_string();
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            return Err(ClientError::Rpc { code, message });
        }
        frame
            .get("result")
            .cloned()
            .ok_or_else(|| ClientError::Protocol("response has neither result nor error".into()))
    }
}

fn is_event_notification(frame: &Value) -> bool {
    frame.get("id").is_none() && frame.get("method").and_then(Value::as_str) == Some("event")
}

fn extract_event(frame: &Value) -> Option<Value> {
    if is_event_notification(frame) {
        frame.get("params").cloned()
    } else {
        None
    }
}
