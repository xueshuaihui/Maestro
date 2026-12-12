//! IPC client: connect, handshake and one bounded request/response round trip
//! over the ADR-0008 loopback shell.
//!
//! This is the reusable implementation the desktop supervisor's probe/mutation
//! calls delegate to. Error classification mirrors the frozen
//! `ProbeFailure` semantics: `Connect` (process gone), `Timeout` (absolute
//! budget expired), `Protocol` (bytes came back but they are not a contract
//! envelope) and `Rpc` (a well-formed `ErrorResponse`).

use std::fmt;
use std::io::{BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use crate::envelope::{self, Reply};
use crate::json::Json;
use crate::shell::{self, FrameReadError, ShellError};

/// Why a round trip failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Connection refused / reset — the process is gone. Carries the
    /// `std::io::ErrorKind` name of the underlying socket error.
    Connect(String),
    /// The absolute budget expired without a complete answer.
    Timeout,
    /// Bytes came back but they are not a contract envelope.
    Protocol(String),
    /// The daemon answered with a well-formed `ErrorResponse`.
    Rpc(envelope::RpcErrorInfo),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Connect(kind) => write!(f, "connect failed: {kind}"),
            Failure::Timeout => write!(f, "the round-trip budget expired"),
            Failure::Protocol(detail) => write!(f, "protocol error: {detail}"),
            Failure::Rpc(error) => write!(f, "rpc error {}: {}", error.code, error.message),
        }
    }
}

impl std::error::Error for Failure {}

/// One bounded JSON-RPC round trip over the loopback shell.
///
/// * `request_envelope` must be a `CommandEnvelope` object; the server
///   re-validates it on its side, so client and server validation are
///   symmetric by construction.
/// * One absolute deadline covers connect + write + read; the budget never
///   adds up phase by phase.
/// * `expected_id` is the correlation id the response must echo back.
pub fn call_once(
    address: &SocketAddr,
    token: &str,
    expected_id: &str,
    request_envelope: &Json,
    budget: Duration,
) -> Result<Json, Failure> {
    let frame = shell::encode_request_shell(token, request_envelope)
        .map_err(|error| Failure::Protocol(error.to_string()))?;
    // One absolute deadline for the whole round trip, not three independent
    // socket timeouts: connect + write + read may never add up while the
    // contract still promises a bounded probe.
    let deadline = Instant::now() + budget;
    let remaining = || deadline.saturating_duration_since(Instant::now());

    let stream = TcpStream::connect_timeout(address, budget)
        .map_err(|error| Failure::Connect(error.kind().to_string()))?;
    let _ = stream.set_read_timeout(Some(budget));
    let _ = stream.set_write_timeout(Some(budget));
    let mut writer = stream
        .try_clone()
        .map_err(|error| Failure::Connect(error.kind().to_string()))?;
    let mut reader = BufReader::new(stream);

    let mut payload = frame;
    payload.push('\n');
    if remaining().is_zero() {
        return Err(Failure::Timeout);
    }
    let _ = writer.set_write_timeout(Some(remaining()));
    writer
        .write_all(payload.as_bytes())
        .map_err(|error| Failure::Connect(error.kind().to_string()))?;
    let _ = writer.flush();
    if remaining().is_zero() {
        return Err(Failure::Timeout);
    }
    let _ = reader.get_ref().set_read_timeout(Some(remaining()));

    let line = match shell::read_frame(&mut reader) {
        Ok(line) => line,
        Err(FrameReadError::Eof) => {
            return Err(Failure::Protocol(
                "channel closed without a response".into(),
            ))
        }
        Err(FrameReadError::Io(ref error)) if FrameReadError::is_timeout_kind(error.kind()) => {
            return Err(Failure::Timeout)
        }
        Err(FrameReadError::Io(error)) => return Err(Failure::Connect(error.kind().to_string())),
        Err(other) => return Err(Failure::Protocol(other.to_string())),
    };
    if remaining().is_zero() {
        return Err(Failure::Timeout);
    }
    let value =
        Json::parse(&line).map_err(|_| Failure::Protocol("frame is not valid JSON".into()))?;
    let response_shell = shell::parse_response_shell(&value)
        .map_err(|error: ShellError| Failure::Protocol(error.to_string()))?;
    match envelope::validate_response_envelope(response_shell.response, expected_id) {
        Ok(Reply::Success(result)) => Ok(result),
        Ok(Reply::Error(info)) => Err(Failure::Rpc(info)),
        Err(error) => Err(Failure::Protocol(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn envelope(id: &str) -> Json {
        Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str(id.into())),
            ("method".to_string(), Json::Str("cli.healthCheck".into())),
            ("params".to_string(), Json::Object(Vec::new())),
        ])
    }

    /// What the stub daemon does after accepting.
    enum Stub {
        /// Answer with a raw line (any bytes), then close.
        Answer(String),
        /// Never answer; just hold the connection until the client times out.
        Silent,
        /// Close immediately without reading: the client's unread frame in the
        /// receive queue makes the kernel answer with a TCP RST.
        Reset,
    }

    fn stub_daemon(behaviour: Stub) -> SocketAddr {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
        let address = listener.local_addr().expect("addr");
        thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            // The Reset stub must NOT read: unread data is what forces the RST.
            if !matches!(behaviour, Stub::Reset) {
                let _ = shell::read_frame(&mut reader);
            }
            match behaviour {
                Stub::Answer(line) => {
                    let mut stream = stream;
                    let _ = stream.write_all(line.as_bytes());
                    let _ = stream.flush();
                }
                Stub::Silent => thread::sleep(Duration::from_millis(300)),
                Stub::Reset => {
                    // Never read a byte: closing a socket that still holds the
                    // client's unread frame makes the kernel send a TCP RST,
                    // which the client must classify as `Connect`, never as a
                    // timeout or a protocol error.
                    thread::sleep(Duration::from_millis(100));
                    drop(reader);
                    drop(stream);
                }
            }
        });
        address
    }

    #[test]
    fn refused_connect_is_classified_as_connect() {
        // Port 1 on loopback is never served by this suite: a connect attempt
        // is refused, which is exactly the "process is gone" case.
        let address = SocketAddr::from(([127, 0, 0, 1], 1));
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(500),
        )
        .expect_err("refused");
        match failure {
            Failure::Connect(kind) => assert_eq!(kind, "connection refused"),
            other => panic!("expected Connect, got {other:?}"),
        }
    }

    #[test]
    fn a_silent_daemon_is_a_timeout_not_a_protocol_error() {
        let address = stub_daemon(Stub::Silent);
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(150),
        )
        .expect_err("silent");
        assert_eq!(failure, Failure::Timeout);
    }

    #[test]
    fn a_reset_connection_is_classified_as_connect() {
        let address = stub_daemon(Stub::Reset);
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(1_000),
        )
        .expect_err("reset");
        match failure {
            // Reset or broken pipe — either way the peer is gone, and the
            // classification must be Connect, never Timeout or Protocol.
            Failure::Connect(_) => {}
            other => panic!("expected Connect, got {other:?}"),
        }
    }

    #[test]
    fn a_non_json_answer_is_a_protocol_error() {
        let address = stub_daemon(Stub::Answer("not json\n".to_string()));
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(1_000),
        )
        .expect_err("garbage");
        assert!(matches!(failure, Failure::Protocol(_)));
    }

    #[test]
    fn a_closed_channel_without_an_answer_is_protocol_not_timeout() {
        let address = stub_daemon(Stub::Answer(String::new()));
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(1_000),
        )
        .expect_err("closed");
        assert!(matches!(failure, Failure::Protocol(_)));
    }

    #[test]
    fn a_well_formed_error_response_becomes_an_rpc_failure() {
        let error = envelope::error_envelope(
            &Json::Str("cid-1".into()),
            "IPC_INVALID_ARGUMENT",
            "method must be a string",
            false,
            Some("cid-1"),
        );
        let line = shell::encode_response_shell("t", &error).expect("encode") + "\n";
        let address = stub_daemon(Stub::Answer(line));
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(1_000),
        )
        .expect_err("rpc error");
        match failure {
            Failure::Rpc(info) => {
                assert_eq!(info.code, "IPC_INVALID_ARGUMENT");
                assert_eq!(info.correlation_id, Some("cid-1".to_string()));
            }
            other => panic!("expected Rpc, got {other:?}"),
        }
    }

    #[test]
    fn a_success_round_trip_returns_the_result_and_enforces_the_contract() {
        let success = envelope::success_envelope(
            &Json::Str("cid-1".into()),
            Json::Object(vec![("ok".to_string(), Json::Bool(true))]),
            "1.6.0",
        );
        let line = shell::encode_response_shell("t", &success).expect("encode") + "\n";
        let address = stub_daemon(Stub::Answer(line));
        let result = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(1_000),
        )
        .expect("round trip");
        assert_eq!(result.get("ok").and_then(Json::as_bool), Some(true));

        // contract_version must be a string when present.
        let bad_version = envelope::success_envelope(
            &Json::Str("cid-1".into()),
            Json::Object(Vec::new()),
            "1.6.0",
        );
        let line = {
            let Json::Object(mut fields) = bad_version else {
                unreachable!()
            };
            for (key, value) in fields.iter_mut() {
                if key == "contract_version" {
                    *value = Json::UInt(7);
                }
            }
            shell::encode_response_shell("t", &Json::Object(fields)).expect("encode") + "\n"
        };
        let address = stub_daemon(Stub::Answer(line));
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(1_000),
        )
        .expect_err("bad contract_version");
        assert!(matches!(failure, Failure::Protocol(_)));
    }

    #[test]
    fn result_and_error_are_mutually_exclusive_on_the_wire() {
        let both = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            ("result".to_string(), Json::Null),
            ("error".to_string(), Json::Object(Vec::new())),
        ]);
        let line = shell::encode_response_shell("t", &both).expect("encode") + "\n";
        let address = stub_daemon(Stub::Answer(line));
        let failure = call_once(
            &address,
            "t",
            "cid-1",
            &envelope("cid-1"),
            Duration::from_millis(1_000),
        )
        .expect_err("both members");
        assert!(matches!(failure, Failure::Protocol(_)));
    }
}
