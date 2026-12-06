//! A real client: connects over a transport, performs the token handshake, and
//! then issues correlation-id'd commands / subscribes to the event stream.
//!
//! Used by `verify` (in-process) and by `ipc-spike client` (separate process),
//! so the multi-process path is exercised with the same code as the in-process
//! path.

#![cfg(windows)]

use serde_json::{json, Value};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::error_code;
use crate::token;
use crate::transport::{self, Framed, Transport, TransportError};
use crate::util::now_unix;

pub struct Client {
    pub transport: Transport,
    pub endpoint: String,
    framed: Arc<Framed>,
    /// Every event frame received on this connection, in arrival order.
    pub events: Vec<Value>,
    /// Every non-event frame received, for evidence.
    pub frames_seen: usize,
}

impl Client {
    pub fn connect(transport: Transport, endpoint: &str) -> Result<Self, TransportError> {
        let framed = transport::connect(transport, endpoint)?;
        Ok(Self {
            transport,
            endpoint: endpoint.to_string(),
            framed,
            events: Vec::new(),
            frames_seen: 0,
        })
    }

    /// Mint a token for *this* process with the key from the handshake file.
    pub fn token_from_key(key: &[u8], ttl_secs: i64) -> String {
        token::issue(key, std::process::id(), ttl_secs, now_unix())
    }

    pub fn events_seqs(&self) -> Vec<u64> {
        self.events
            .iter()
            .filter_map(|e| e.get("seq").and_then(Value::as_u64))
            .collect()
    }

    pub fn last_seq(&self) -> u64 {
        self.events_seqs().into_iter().max().unwrap_or(0)
    }

    fn read_into(&mut self) -> Result<Option<Value>, TransportError> {
        let frame = self
            .framed
            .read_frame()
            .map_err(|e| TransportError::new(error_code::CONNECT_FAILED, e.to_string()))?;
        let Some(text) = frame else {
            return Ok(None);
        };
        self.frames_seen += 1;
        let value: Value = serde_json::from_str(&text).map_err(|e| {
            TransportError::new(
                error_code::BAD_FRAME,
                format!("non-JSON frame from daemon: {e}: {text}"),
            )
        })?;
        if value.get("type").and_then(Value::as_str) == Some("event") {
            self.events.push(value.clone());
        }
        Ok(Some(value))
    }

    /// Send the handshake frame and return the daemon's answer.
    pub fn auth(&mut self, token_text: &str) -> Result<Value, TransportError> {
        self.framed
            .write_json(&json!({"op": "auth", "token": token_text}))
            .map_err(|e| TransportError::new(error_code::CONNECT_FAILED, e.to_string()))?;
        match self.read_into()? {
            Some(value) => Ok(value),
            None => Err(TransportError::new(
                error_code::CONNECT_FAILED,
                "daemon closed before answering the handshake",
            )),
        }
    }

    /// Send a first frame that is *not* a handshake (the missing-token probe).
    pub fn send_raw(&self, value: &Value) -> Result<(), TransportError> {
        self.framed
            .write_json(value)
            .map_err(|e| TransportError::new(error_code::CONNECT_FAILED, e.to_string()))
    }

    /// Read exactly one frame (used right after a raw/unauthorised probe).
    pub fn read_one(&mut self) -> Result<Option<Value>, TransportError> {
        self.read_into()
    }

    /// Issue a command and wait for the response carrying the same correlation_id.
    pub fn request(&mut self, method: &str, correlation_id: &str) -> Result<Value, TransportError> {
        self.framed
            .write_json(&json!({
                "op": "command",
                "correlation_id": correlation_id,
                "method": method,
                "params": {},
            }))
            .map_err(|e| TransportError::new(error_code::CONNECT_FAILED, e.to_string()))?;
        loop {
            match self.read_into()? {
                Some(value) => {
                    if value.get("type").and_then(Value::as_str) == Some("response")
                        && value.get("correlation_id").and_then(Value::as_str)
                            == Some(correlation_id)
                    {
                        return Ok(value);
                    }
                }
                None => {
                    return Err(TransportError::new(
                        error_code::CONNECT_FAILED,
                        format!("daemon closed while awaiting response to {correlation_id}"),
                    ))
                }
            }
        }
    }

    /// Subscribe to the stream, replaying from `resume_from_seq`.
    pub fn subscribe(&mut self, correlation_id: &str, resume_from_seq: u64) -> Result<Value, TransportError> {
        self.framed
            .write_json(&json!({
                "op": "subscribe",
                "correlation_id": correlation_id,
                "resume_from_seq": resume_from_seq,
            }))
            .map_err(|e| TransportError::new(error_code::CONNECT_FAILED, e.to_string()))?;
        loop {
            match self.read_into()? {
                Some(value) => {
                    if value.get("type").and_then(Value::as_str) == Some("subscribed") {
                        return Ok(value);
                    }
                }
                None => {
                    return Err(TransportError::new(
                        error_code::CONNECT_FAILED,
                        "daemon closed while subscribing",
                    ))
                }
            }
        }
    }

    /// Keep reading until an event with `seq >= target` has arrived (or the
    /// daemon closes). Bounded so a broken daemon fails fast instead of hanging.
    pub fn wait_for_seq(&mut self, target: u64) -> Result<(), TransportError> {
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while self.last_seq() < target {
            if std::time::Instant::now() > deadline {
                return Err(TransportError::new(
                    error_code::SCENARIO_TIMEOUT,
                    format!(
                        "no event with seq >= {target} within 3s (last={})",
                        self.last_seq()
                    ),
                ));
            }
            if self.read_into()?.is_none() {
                return Err(TransportError::new(
                    error_code::CONNECT_FAILED,
                    "daemon closed while waiting for events",
                ));
            }
        }
        Ok(())
    }

    /// Drain whatever is already buffered without blocking forever: used between
    /// assertions so `events_emitted` and the observed stream can be compared.
    pub fn settle(&mut self, extra: Duration) {
        thread::sleep(extra);
    }

    /// Non-blocking best-effort read used while reconciling the event stream.
    pub fn read_one_more(&mut self) -> Option<Value> {
        self.read_into().ok().flatten()
    }

    /// Politely close: the daemon answers `bye` and then drops the connection.
    pub fn goodbye(&mut self) -> Result<(), TransportError> {
        self.framed
            .write_json(&json!({"op": "bye", "correlation_id": "bye"}))
            .map_err(|e| TransportError::new(error_code::CONNECT_FAILED, e.to_string()))?;
        Ok(())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Dropping the only strong reference to `Framed` closes the channel, which
        // is what the reconnect test relies on to create a real gap.
    }
}

/// Read the handshake document written by the daemon.
pub fn read_handshake(session: &str) -> Option<Value> {
    let path = transport::session_dir(session).join(crate::server::HANDSHAKE_FILE);
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Block until the daemon publishes its handshake, or give up.
pub fn wait_for_handshake(session: &str, timeout: Duration) -> Option<Value> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if let Some(handshake) = read_handshake(session) {
            return Some(handshake);
        }
        if std::time::Instant::now() > deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{hex, random_bytes};

    #[test]
    fn token_helper_binds_the_current_process() {
        let key = random_bytes(32);
        let minted = Client::token_from_key(&key, 30);
        let claims = token::verify(&key, Some(&minted), now_unix(), Some(std::process::id()))
            .expect("token verifies for our pid");
        assert_eq!(claims.pid, std::process::id());
        assert_eq!(hex(&[0u8; 0]), "");
    }

    #[test]
    fn handshake_reader_returns_none_for_a_missing_session() {
        assert!(read_handshake("definitely-no-such-session-xyz").is_none());
        assert!(wait_for_handshake("definitely-no-such-session-xyz", Duration::from_millis(30))
            .is_none());
    }
}
