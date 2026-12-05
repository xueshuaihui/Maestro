//! Short-lived bearer token: `<base64url(payload)>.<hex(hmac_sha256(key,payload))>`.
//!
//! `payload` is the compact JSON form of [`Claims`] (nonce, pid, issued_at_unix,
//! expires_at_unix, scope). The daemon never publishes the HMAC key; it only
//! writes it into a DACL-protected handshake file readable by the current user
//! and SYSTEM, so "can read the key" *is* the authorization primitive.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error_code;
use crate::util::{b64url_decode, b64url_encode, ct_eq, hex, hmac_sha256, unhex};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claims {
    pub nonce: String,
    pub pid: u32,
    pub issued_at_unix: i64,
    pub expires_at_unix: i64,
    #[serde(default)]
    pub scope: String,
}

/// Why a token was refused. Maps 1:1 onto the stable error codes in the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    /// No token was presented at all (handshake frame was not `op=auth`).
    Missing,
    /// Malformed, wrong signature, unknown scope or pid mismatch.
    Invalid(&'static str),
    /// Correctly signed but past `expires_at_unix`.
    Expired,
}

impl TokenError {
    pub fn code(&self) -> &'static str {
        match self {
            TokenError::Missing => error_code::AUTH_REQUIRED,
            TokenError::Invalid(_) => error_code::AUTH_INVALID,
            TokenError::Expired => error_code::AUTH_EXPIRED,
        }
    }

    pub fn reason(&self) -> &'static str {
        match self {
            TokenError::Missing => "missing_token",
            TokenError::Invalid(reason) => reason,
            TokenError::Expired => "expired_token",
        }
    }
}

pub const SCOPE: &str = "maestro-ipc-spike/session";

/// Mint a token for `pid` valid for `ttl_secs` seconds from `now`.
pub fn issue(key: &[u8], pid: u32, ttl_secs: i64, now: i64) -> String {
    issue_with_nonce(key, pid, ttl_secs, now, &hex(&crate::util::random_bytes(12)))
}

/// Same as [`issue`] with an explicit nonce (used by tests for determinism).
pub fn issue_with_nonce(key: &[u8], pid: u32, ttl_secs: i64, now: i64, nonce: &str) -> String {
    let claims = Claims {
        nonce: nonce.to_string(),
        pid,
        issued_at_unix: now,
        expires_at_unix: now + ttl_secs,
        scope: SCOPE.to_string(),
    };
    let payload = serde_json::to_string(&claims).unwrap_or_else(|_| "{}".to_string());
    let payload_b64 = b64url_encode(payload.as_bytes());
    let sig = hex(&hmac_sha256(key, payload_b64.as_bytes()));
    format!("{payload_b64}.{sig}")
}

/// Verify a presented token.
///
/// Order matters for the stable codes: shape -> signature -> expiry -> scope ->
/// pid binding. A tampered signature never reaches the expiry branch, and an
/// expired-but-genuine token is reported as `AUTH_EXPIRED` (not `AUTH_INVALID`).
pub fn verify(
    key: &[u8],
    token: Option<&str>,
    now: i64,
    peer_pid: Option<u32>,
) -> Result<Claims, TokenError> {
    let raw = token.ok_or(TokenError::Missing)?;
    if raw.len() > 4096 {
        return Err(TokenError::Invalid("token_too_long"));
    }
    let (payload_b64, sig_hex) = raw
        .split_once('.')
        .ok_or(TokenError::Invalid("malformed_token"))?;
    if payload_b64.is_empty() || sig_hex.is_empty() || sig_hex.contains('.') {
        return Err(TokenError::Invalid("malformed_token"));
    }
    let presented_sig = unhex(sig_hex).ok_or(TokenError::Invalid("signature_not_hex"))?;
    let expected_sig = hmac_sha256(key, payload_b64.as_bytes());
    if !ct_eq(&presented_sig, &expected_sig) {
        return Err(TokenError::Invalid("bad_signature"));
    }
    let payload = b64url_decode(payload_b64).ok_or(TokenError::Invalid("payload_not_base64url"))?;
    let claims: Claims =
        serde_json::from_slice(&payload).map_err(|_| TokenError::Invalid("payload_not_claims"))?;
    if claims.scope != SCOPE {
        return Err(TokenError::Invalid("unknown_scope"));
    }
    if claims.expires_at_unix <= now {
        return Err(TokenError::Expired);
    }
    if claims.issued_at_unix > now + 60 {
        return Err(TokenError::Invalid("issued_in_future"));
    }
    if let Some(expected_pid) = peer_pid {
        if claims.pid != expected_pid {
            return Err(TokenError::Invalid("pid_mismatch"));
        }
    }
    Ok(claims)
}

/// The rejection frame the daemon sends before it closes the connection.
pub fn rejection_frame(err: &TokenError, pid_seen: Option<u32>, transport: &str) -> serde_json::Value {
    json!({
        "type": "auth_rejected",
        "rejected": true,
        "error_code": err.code(),
        "reason": err.reason(),
        "peer": {
            "transport": transport,
            "client_pid": pid_seen,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";
    const NOW: i64 = 1_796_515_200;

    #[test]
    fn ac01_valid_token_is_accepted() {
        let token = issue_with_nonce(KEY, 4242, 30, NOW, "n1");
        let claims = verify(KEY, Some(&token), NOW + 5, Some(4242)).expect("valid token");
        assert_eq!(claims.pid, 4242);
        assert_eq!(claims.nonce, "n1");
        assert_eq!(claims.expires_at_unix, NOW + 30);
        assert_eq!(claims.scope, SCOPE);
    }

    #[test]
    fn ac01_missing_token_is_auth_required() {
        let err = verify(KEY, None, NOW, Some(1)).unwrap_err();
        assert_eq!(err, TokenError::Missing);
        assert_eq!(err.code(), "AUTH_REQUIRED");
        assert_eq!(err.reason(), "missing_token");
    }

    #[test]
    fn ac01_bad_signature_is_auth_invalid() {
        let token = issue_with_nonce(KEY, 4242, 30, NOW, "n1");
        let (payload, sig) = token.split_once('.').expect("two parts");
        let mut flipped = sig.to_string();
        let first = if sig.starts_with('a') { 'b' } else { 'a' };
        flipped.replace_range(0..1, &first.to_string());
        let err = verify(KEY, Some(&format!("{payload}.{flipped}")), NOW, Some(4242)).unwrap_err();
        assert_eq!(err, TokenError::Invalid("bad_signature"));
        assert_eq!(err.code(), "AUTH_INVALID");

        // A token signed with a different key must not verify either.
        let err = verify(b"another key", Some(&token), NOW, Some(4242)).unwrap_err();
        assert_eq!(err.code(), "AUTH_INVALID");
    }

    #[test]
    fn ac01_expired_token_is_auth_expired() {
        let token = issue_with_nonce(KEY, 4242, 1, NOW, "n1");
        assert!(verify(KEY, Some(&token), NOW, Some(4242)).is_ok());
        let err = verify(KEY, Some(&token), NOW + 2, Some(4242)).unwrap_err();
        assert_eq!(err, TokenError::Expired);
        assert_eq!(err.code(), "AUTH_EXPIRED");
    }

    #[test]
    fn token_is_bound_to_the_presenting_process() {
        let token = issue_with_nonce(KEY, 1000, 30, NOW, "n1");
        let err = verify(KEY, Some(&token), NOW, Some(2000)).unwrap_err();
        assert_eq!(err, TokenError::Invalid("pid_mismatch"));
        // When the transport cannot report a peer pid, the binding is skipped.
        assert!(verify(KEY, Some(&token), NOW, None).is_ok());
    }

    #[test]
    fn ac01_malformed_tokens_are_refused_not_panicking() {
        for bad in [
            "",
            ".",
            "abc",
            "abc.",
            ".deadbeef",
            "a.b.c",
            "!!!!.00ff",
            "eyJhIjoxfQ.not-hex",
        ] {
            let err = verify(KEY, Some(bad), NOW, None).unwrap_err();
            assert_eq!(err.code(), "AUTH_INVALID", "token {bad:?}");
        }
    }

    #[test]
    fn payload_mutation_without_reordering_is_detected() {
        // Re-encode claims with a longer expiry but keep the original signature.
        let token = issue_with_nonce(KEY, 4242, 30, NOW, "n1");
        let (_, sig) = token.split_once('.').expect("two parts");
        let forged_claims = Claims {
            nonce: "n1".into(),
            pid: 4242,
            issued_at_unix: NOW,
            expires_at_unix: NOW + 100_000,
            scope: SCOPE.into(),
        };
        let forged_payload = b64url_encode(serde_json::to_string(&forged_claims).unwrap().as_bytes());
        let err = verify(KEY, Some(&format!("{forged_payload}.{sig}")), NOW, Some(4242)).unwrap_err();
        assert_eq!(err.code(), "AUTH_INVALID");
    }

    #[test]
    fn rejection_frame_carries_code_and_peer() {
        let frame = rejection_frame(&TokenError::Expired, Some(777), "pipe");
        assert_eq!(frame["type"], "auth_rejected");
        assert_eq!(frame["rejected"], true);
        assert_eq!(frame["error_code"], "AUTH_EXPIRED");
        assert_eq!(frame["peer"]["client_pid"], 777);
        assert_eq!(frame["peer"]["transport"], "pipe");
    }
}
