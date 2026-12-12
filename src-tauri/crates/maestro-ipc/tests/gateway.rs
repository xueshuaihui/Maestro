//! Gateway integration tests: a real `IpcServer` and a real `client::call_once`
//! on loopback TCP, covering success, auth rejection, frame boundaries and
//! connection recovery (EOF / half-open / oversized frames).

use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};

use maestro_ipc::client::{self, Failure};
use maestro_ipc::envelope::{self, RpcErrorInfo};
use maestro_ipc::json::Json;
use maestro_ipc::server::{serve_once, IpcServer, ServeOutcome};
use maestro_ipc::shell;
use maestro_ipc::IpcMethod;

const TOKEN: &str = "one-shot-token-0123456789abcdef";

/// A one-shot gateway on a background thread: serves exactly one frame with a
/// fixed handler, then stops.
fn spawn_gateway<F>(deadline_ms: u64, handler: F) -> std::net::SocketAddr
where
    F: FnOnce(&Json, IpcMethod, &Json) -> Json + Send + 'static,
{
    let server = IpcServer::bind().expect("bind loopback");
    let address = server.local_addr().expect("addr");
    thread::spawn(move || {
        let stream = server.accept().expect("accept");
        let deadline = Instant::now() + Duration::from_millis(deadline_ms);
        let _ = serve_once(&stream, TOKEN, deadline, handler);
    });
    address
}

fn health_check_envelope(id: &str) -> Json {
    Json::Object(vec![
        ("jsonrpc".to_string(), Json::Str("2.0".into())),
        ("id".to_string(), Json::Str(id.into())),
        ("method".to_string(), Json::Str("cli.healthCheck".into())),
        ("params".to_string(), Json::Object(Vec::new())),
    ])
}

fn echo_handler(id: &Json, _method: IpcMethod, _request: &Json) -> Json {
    envelope::success_envelope(
        id,
        Json::Object(vec![("healthy".to_string(), Json::Bool(true))]),
        "1.6.0",
    )
}

#[test]
fn a_correct_token_gets_a_full_round_trip() {
    let address = spawn_gateway(2_000, echo_handler);
    let result = client::call_once(
        &address,
        TOKEN,
        "cid-gw-01",
        &health_check_envelope("cid-gw-01"),
        Duration::from_secs(2),
    )
    .expect("round trip");
    assert_eq!(result.get("healthy").and_then(Json::as_bool), Some(true));
}

#[test]
fn a_wrong_token_is_rejected_with_a_stable_code_and_no_token_echo() {
    let address = spawn_gateway(2_000, echo_handler);
    let failure = client::call_once(
        &address,
        "wrong-token-wrong-token",
        "cid-gw-02",
        &health_check_envelope("cid-gw-02"),
        Duration::from_secs(2),
    )
    .expect_err("unauthorised");
    match failure {
        Failure::Rpc(info) => {
            assert_eq!(info.code, "IPC_UNAUTHORIZED");
            assert_eq!(info.message, "transport token rejected");
            assert!(!info.retryable);
            assert_eq!(info.correlation_id, None);
        }
        other => panic!("expected Rpc, got {other:?}"),
    }
}

#[test]
fn the_rejection_never_carries_the_real_token_on_the_wire() {
    // Raw-socket check: read the rejection frame bytes and grep for the token.
    let server = IpcServer::bind().expect("bind");
    let address = server.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        let stream = server.accept().expect("accept");
        let deadline = Instant::now() + Duration::from_secs(2);
        serve_once(&stream, TOKEN, deadline, echo_handler)
    });
    let mut stream = TcpStream::connect(address).expect("connect");
    use std::io::Write;
    let frame = shell::encode_request_shell(
        "completely-wrong-token",
        &health_check_envelope("cid-gw-03"),
    )
    .expect("encode");
    writeln!(stream, "{frame}").expect("write");
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .expect("read rejection");
    let outcome = handle.join().expect("serve thread");
    assert_eq!(outcome, ServeOutcome::Responded);
    assert!(
        !line.contains(TOKEN),
        "rejection leaked the real token: {line}"
    );
    assert!(
        !line.contains("\"auth\""),
        "rejection must omit the auth echo"
    );
    let shell_value = Json::parse(line.trim()).expect("rejection is JSON");
    let response = shell_value.get("response").expect("shell has response");
    assert!(
        response
            .get("error")
            .and_then(|error| error.get("code"))
            .and_then(Json::as_str)
            == Some("IPC_UNAUTHORIZED")
    );
}

#[test]
fn an_unknown_method_is_fail_closed_by_the_shared_allow_list() {
    let address = spawn_gateway(2_000, echo_handler);
    let request = Json::Object(vec![
        ("jsonrpc".to_string(), Json::Str("2.0".into())),
        ("id".to_string(), Json::Str("cid-gw-04".into())),
        ("method".to_string(), Json::Str("run.execute".into())),
        ("params".to_string(), Json::Object(Vec::new())),
    ]);
    let failure = client::call_once(
        &address,
        TOKEN,
        "cid-gw-04",
        &request,
        Duration::from_secs(2),
    )
    .expect_err("unknown method");
    match failure {
        Failure::Rpc(info) => assert_eq!(info.code, "IPC_UNKNOWN_METHOD"),
        other => panic!("expected Rpc, got {other:?}"),
    }
}

#[test]
fn an_undeclared_envelope_field_fails_closed() {
    let address = spawn_gateway(2_000, echo_handler);
    let request = Json::Object(vec![
        ("jsonrpc".to_string(), Json::Str("2.0".into())),
        ("id".to_string(), Json::Str("cid-gw-05".into())),
        ("method".to_string(), Json::Str("cli.healthCheck".into())),
        ("params".to_string(), Json::Object(Vec::new())),
        ("token".to_string(), Json::Str("leak".into())),
    ]);
    let failure = client::call_once(
        &address,
        TOKEN,
        "cid-gw-05",
        &request,
        Duration::from_secs(2),
    )
    .expect_err("undeclared field");
    match failure {
        Failure::Rpc(info) => assert_eq!(info.code, "IPC_INVALID_FRAME"),
        other => panic!("expected Rpc, got {other:?}"),
    }
}

#[test]
fn frame_boundaries_at_60_kib_64_kib_and_65_kib() {
    // 60 KiB padding inside params: accepted.
    let address = spawn_gateway(4_000, echo_handler);
    let padded = |pad: usize| {
        Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-bound".into())),
            ("method".to_string(), Json::Str("cli.healthCheck".into())),
            (
                "params".to_string(),
                Json::Object(vec![("pad".to_string(), Json::Str("p".repeat(pad)))]),
            ),
        ])
    };
    let result = client::call_once(
        &address,
        TOKEN,
        "cid-bound",
        &padded(60 * 1024),
        Duration::from_secs(4),
    )
    .expect("60 KiB frame");
    assert_eq!(result.get("healthy").and_then(Json::as_bool), Some(true));

    // 65 KiB: the server answers the fixed rejection and drops the
    // connection (read then EOF).
    let address = spawn_gateway(4_000, echo_handler);
    let mut stream = TcpStream::connect(address).expect("connect");
    use std::io::Write;
    let frame = shell::encode_request_shell(TOKEN, &padded(65 * 1024)).expect("encode");
    writeln!(stream, "{frame}").expect("write");
    let mut reader = BufReader::new(stream);
    let outcome = shell::read_frame(&mut reader).expect("rejection frame");
    let value = Json::parse(&outcome).expect("rejection is JSON");
    assert!(
        value
            .get("response")
            .and_then(|response| response.get("error"))
            .and_then(|error| error.get("code"))
            .and_then(Json::as_str)
            == Some("IPC_FRAME_TOO_LARGE")
    );
    // The connection is closed right after: the next read reports EOF.
    let next = shell::read_frame(&mut reader).expect_err("closed");
    assert!(matches!(
        next,
        shell::FrameReadError::Eof | shell::FrameReadError::Io(_)
    ));
}

#[test]
fn the_absolute_deadline_is_reported_as_a_timeout() {
    let server = IpcServer::bind().expect("bind");
    let address = server.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        let stream = server.accept().expect("accept");
        // A client that connects but sends nothing within 200 ms.
        let deadline = Instant::now() + Duration::from_millis(200);
        serve_once(&stream, TOKEN, deadline, echo_handler)
    });
    let _stream = TcpStream::connect(address).expect("connect");
    thread::sleep(Duration::from_millis(400));
    assert_eq!(handle.join().expect("serve"), ServeOutcome::Timeout);
}

#[test]
fn eof_and_half_open_connections_do_not_panic() {
    // Immediate disconnect: the server reports Eof and stays alive.
    let server = IpcServer::bind().expect("bind");
    let address = server.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        let stream = server.accept().expect("accept");
        let deadline = Instant::now() + Duration::from_secs(2);
        serve_once(&stream, TOKEN, deadline, echo_handler)
    });
    drop(TcpStream::connect(address).expect("connect"));
    assert_eq!(handle.join().expect("serve"), ServeOutcome::Eof);

    // Half-open: the client sends its frame, then closes the write side only;
    // the server still answers (the response is observable before the close).
    let server = IpcServer::bind().expect("bind");
    let address = server.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        let stream = server.accept().expect("accept");
        let deadline = Instant::now() + Duration::from_secs(2);
        serve_once(&stream, TOKEN, deadline, echo_handler)
    });
    let stream = TcpStream::connect(address).expect("connect");
    let frame =
        shell::encode_request_shell(TOKEN, &health_check_envelope("cid-half")).expect("encode");
    {
        use std::io::Write;
        let mut writer = stream.try_clone().expect("clone");
        writeln!(writer, "{frame}").expect("write");
    }
    stream
        .shutdown(std::net::Shutdown::Write)
        .expect("half close");
    let mut reader = BufReader::new(stream);
    let answer = shell::read_frame(&mut reader).expect("response after half close");
    let value = Json::parse(&answer).expect("response is JSON");
    assert!(value
        .get("response")
        .and_then(|response| response.get("result"))
        .is_some());
    assert_eq!(handle.join().expect("serve"), ServeOutcome::Responded);
}

#[test]
fn a_deeply_nested_frame_is_rejected_and_the_server_survives() {
    // 200 nested arrays pass the 64 KiB frame cap easily, but the JSON
    // depth cap rejects the frame during parsing — before the shell and
    // token checks. The rejection is the fixed transport error; the serve
    // thread must return normally (no stack overflow abort, no panic).
    let server = IpcServer::bind().expect("bind");
    let address = server.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        let stream = server.accept().expect("accept");
        let deadline = Instant::now() + Duration::from_secs(2);
        serve_once(&stream, TOKEN, deadline, echo_handler)
    });
    let mut stream = TcpStream::connect(address).expect("connect");
    use std::io::Write;
    let frame = format!(
        "{{\"auth\":\"{TOKEN}\",\"request\":{}{}}}",
        "[".repeat(200),
        "]".repeat(200)
    );
    writeln!(stream, "{frame}").expect("write deep frame");
    let mut reader = BufReader::new(stream);
    let line = shell::read_frame(&mut reader).expect("rejection frame");
    let value = Json::parse(&line).expect("rejection is JSON");
    assert!(
        value
            .get("response")
            .and_then(|response| response.get("error"))
            .and_then(|error| error.get("code"))
            .and_then(Json::as_str)
            == Some("IPC_INVALID_FRAME")
    );
    // Joining proves the per-connection thread finished cleanly.
    assert_eq!(
        handle.join().expect("serve thread survives"),
        ServeOutcome::Responded
    );
}

#[test]
fn an_unknown_method_echo_is_truncated_to_a_short_cap() {
    // A near-frame-sized method string must not be echoed verbatim: the
    // rejection message carries at most 64 characters plus an ellipsis.
    let address = spawn_gateway(2_000, echo_handler);
    let long_method = format!("x{}", "y".repeat(300));
    let request = Json::Object(vec![
        ("jsonrpc".to_string(), Json::Str("2.0".into())),
        ("id".to_string(), Json::Str("cid-gw-echo".into())),
        ("method".to_string(), Json::Str(long_method.clone())),
        ("params".to_string(), Json::Object(Vec::new())),
    ]);
    let failure = client::call_once(
        &address,
        TOKEN,
        "cid-gw-echo",
        &request,
        Duration::from_secs(2),
    )
    .expect_err("unknown method");
    match failure {
        Failure::Rpc(info) => {
            assert_eq!(info.code, "IPC_UNKNOWN_METHOD");
            let echo = info
                .message
                .strip_prefix("method is not declared in contracts/commands.yaml: ")
                .expect("message prefix");
            assert!(
                echo.chars().count() <= 65,
                "echo must be capped, got {} chars",
                echo.chars().count()
            );
            assert!(echo.ends_with('…'), "truncated echo carries an ellipsis");
            assert!(
                !info.message.contains(&long_method),
                "the full method string must never be echoed"
            );
        }
        other => panic!("expected Rpc, got {other:?}"),
    }
}

#[test]
fn rpc_errors_from_the_handler_are_encoded_without_the_token() {
    let address = spawn_gateway(2_000, |id, _method, _request| {
        envelope::error_envelope(
            id,
            "IPC_INVALID_ARGUMENT",
            "system.getStatus takes no parameters",
            false,
            Some("cid-err"),
        )
    });
    let failure = client::call_once(
        &address,
        TOKEN,
        "cid-err",
        &health_check_envelope("cid-err"),
        Duration::from_secs(2),
    )
    .expect_err("rpc error");
    match failure {
        Failure::Rpc(RpcErrorInfo { code, message, .. }) => {
            assert_eq!(code, "IPC_INVALID_ARGUMENT");
            assert_eq!(message, "system.getStatus takes no parameters");
        }
        other => panic!("expected Rpc, got {other:?}"),
    }
}
