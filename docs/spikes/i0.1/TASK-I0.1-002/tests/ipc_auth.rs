//! Authentication and caller-authorisation paths (acceptance: "非授权本机进程连接被拒").
//!
//! Scope note: every rejection here is produced by the real daemon over a real socket.
//! A *different-UID* peer could not be created on this host (no `sudo`, no second local
//! account), so that single OS-level case is recorded as BLOCKED in `evidence/result.json`
//! instead of being simulated. The peer-credential decision itself is still exercised:
//! `peer_uid_mismatch_is_forbidden` configures the daemon to accept a UID that differs
//! from the one the test process really has.

mod common;

use std::io::Write;
use std::time::Duration;

use maestro_ipc_spike::client::{Client, ClientError};
use maestro_ipc_spike::rpc::{encode_frame, Request};
use maestro_ipc_spike::server::{Daemon, HandshakeFile};
use maestro_ipc_spike::transport::{self, TransportKind};

use common::{start_daemon, start_daemon_with_ttl};

#[test]
fn valid_token_authenticates_and_commands_work() {
    let (mut daemon, _runtime) = start_daemon("auth-ok", TransportKind::Uds);
    let mut client = Client::connect(&daemon.handshake).expect("connect");
    client.set_read_timeout(Some(Duration::from_secs(5))).expect("timeout");

    let auth = client
        .authenticate(&daemon.handshake.token)
        .expect("valid token must authenticate");
    assert_eq!(auth["authenticated"], true);
    assert!(auth["session_id"].as_str().is_some_and(|s| s.starts_with("sess_")));

    let version = client.call("system.getVersion", serde_json::json!({})).expect("call");
    assert_eq!(version["contract_version"], "1.4.0");

    let status = client.call("system.getStatus", serde_json::json!({})).expect("call");
    assert_eq!(status["daemon_state"], "ready");
    assert_eq!(daemon.stats.authenticated.load(std::sync::atomic::Ordering::SeqCst), 1);

    daemon.stop();
}

#[test]
fn wrong_token_is_rejected_and_connection_is_closed() {
    let (mut daemon, _runtime) = start_daemon("auth-wrong", TransportKind::Uds);
    let mut client = Client::connect(&daemon.handshake).expect("connect");

    let mut tampered: Vec<char> = daemon.handshake.token.chars().collect();
    tampered[0] = if tampered[0] == 'a' { 'b' } else { 'a' };
    let tampered: String = tampered.into_iter().collect();

    match client.authenticate(&tampered) {
        Err(ClientError::Rpc { code, .. }) => assert_eq!(code, "UNAUTHENTICATED"),
        other => panic!("expected UNAUTHENTICATED, got {other:?}"),
    }
    assert_eq!(
        daemon.stats.rejected_unauth.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    // The server must not keep the unauthenticated session alive.
    assert!(
        client.call("system.getVersion", serde_json::json!({})).is_err(),
        "commands must not be served after a failed handshake"
    );

    daemon.stop();
}

#[test]
fn missing_token_is_rejected() {
    let (mut daemon, _runtime) = start_daemon("auth-missing", TransportKind::Uds);
    let mut client = Client::connect(&daemon.handshake).expect("connect");
    match client.authenticate("") {
        Err(ClientError::Rpc { code, .. }) => assert_eq!(code, "UNAUTHENTICATED"),
        other => panic!("expected UNAUTHENTICATED, got {other:?}"),
    }
    daemon.stop();
}

#[test]
fn command_before_handshake_is_rejected() {
    let (mut daemon, _runtime) = start_daemon("auth-order", TransportKind::Uds);
    let mut stream =
        transport::connect(TransportKind::Uds, &daemon.handshake.endpoint).expect("raw connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .expect("timeout");
    let mut reader = std::io::BufReader::new(stream.try_clone().expect("clone"));

    // First frame is a normal command, not the handshake.
    let request = Request::new(1, "system.getVersion", serde_json::json!({}));
    let line = encode_frame(&request).expect("encode");
    stream.write_all(line.as_bytes()).expect("write");
    stream.flush().expect("flush");

    let mut response = String::new();
    std::io::BufRead::read_line(&mut reader, &mut response).expect("read error frame");
    let value: serde_json::Value = serde_json::from_str(response.trim_end()).expect("json");
    assert_eq!(value["error"]["code"], "UNAUTHENTICATED");
    assert_eq!(
        daemon.stats.rejected_unauth.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    daemon.stop();
}

#[test]
fn expired_token_is_rejected_with_token_expired() {
    // TTL = 0 makes every minted token expired on arrival: a deterministic, real expiry path.
    let (mut daemon, _runtime) =
        start_daemon_with_ttl("auth-expired", TransportKind::Uds, Duration::ZERO);
    let mut client = Client::connect(&daemon.handshake).expect("connect");
    match client.authenticate(&daemon.handshake.token) {
        Err(ClientError::Rpc { code, .. }) => assert_eq!(code, "TOKEN_EXPIRED"),
        other => panic!("expected TOKEN_EXPIRED, got {other:?}"),
    }
    daemon.stop();
}

#[test]
fn peer_uid_mismatch_is_forbidden() {
    // The daemon accepts a UID that this test process does not have; the kernel-reported
    // peer credential therefore fails the check even though the token is valid.
    let runtime = common::temp_runtime("auth-peer");
    let mut config = maestro_ipc_spike::server::ServerConfig::new(TransportKind::Uds, &runtime);
    config.allowed_uid = Some(transport::current_uid() + 1);
    let mut daemon = Daemon::start(&config).expect("start");

    let mut client = Client::connect(&daemon.handshake).expect("connect");
    match client.authenticate(&daemon.handshake.token) {
        Err(ClientError::Rpc { code, .. }) => assert_eq!(code, "FORBIDDEN_PEER"),
        other => panic!("expected FORBIDDEN_PEER, got {other:?}"),
    }
    assert_eq!(
        daemon.stats.rejected_peer.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "peer rejection must be counted separately from token rejection"
    );
    daemon.stop();
}

#[test]
fn loopback_relies_on_token_only() {
    // No peer credentials exist for TCP on loopback, so a valid token is the only gate and
    // a wrong token must still be rejected.
    let (mut daemon, _runtime) = start_daemon("auth-loopback", TransportKind::Loopback);
    assert!(
        daemon.handshake.endpoint.starts_with("127.0.0.1:"),
        "loopback endpoint must bind the loopback interface"
    );

    let mut good = Client::connect(&daemon.handshake).expect("connect");
    good.authenticate(&daemon.handshake.token).expect("valid token");

    let mut bad = Client::connect(&daemon.handshake).expect("connect");
    match bad.authenticate("not-the-token") {
        Err(ClientError::Rpc { code, .. }) => assert_eq!(code, "UNAUTHENTICATED"),
        other => panic!("expected UNAUTHENTICATED, got {other:?}"),
    }
    daemon.stop();
}

#[test]
fn handshake_file_with_loose_permissions_is_refused() {
    let (mut daemon, _runtime) = start_daemon("auth-file-mode", TransportKind::Uds);
    let path = daemon.handshake_path.clone();
    let mut perms = std::fs::metadata(&path).expect("meta").permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o644);
    std::fs::set_permissions(&path, perms).expect("chmod");

    let error = HandshakeFile::load(&path).expect_err("0644 handshake must be refused");
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    daemon.stop();
}

#[test]
fn socket_and_runtime_dir_permissions_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let (mut daemon, runtime) = start_daemon("auth-perms", TransportKind::Uds);
    let socket_mode = std::fs::metadata(runtime.join("maestro-ipc.sock"))
        .expect("socket meta")
        .permissions()
        .mode()
        & 0o777;
    let dir_mode = std::fs::metadata(&runtime)
        .expect("dir meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(socket_mode, 0o600);
    assert_eq!(dir_mode, 0o700);
    daemon.stop();
}

#[test]
fn unknown_method_returns_stable_error_code() {
    let (mut daemon, _runtime) = start_daemon("auth-method", TransportKind::Uds);
    let mut client = Client::connect(&daemon.handshake).expect("connect");
    client.authenticate(&daemon.handshake.token).expect("auth");
    match client.call("task.start", serde_json::json!({})) {
        Err(ClientError::Rpc { code, .. }) => assert_eq!(code, "METHOD_NOT_FOUND"),
        other => panic!("expected METHOD_NOT_FOUND, got {other:?}"),
    }
    daemon.stop();
}
