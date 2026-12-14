//! Transport shell: frame reading, the ADR-0008 wire shells and the granular
//! incoming-frame projection the desktop daemon consumes.
//!
//! The shell is frozen by ADR-0008 (决策段):
//!
//! * one frame is one line of UTF-8 JSON, capped at [`MAX_FRAME_BYTES`];
//! * request shell  `{"auth":token,"request":CommandEnvelope}`;
//! * response shell `{"auth":token,"response":SuccessResponse|ErrorResponse}`,
//!   where `auth` is echoed **only** for a call that was not rejected — a
//!   rejected peer must never learn the real token from the rejection itself.

use std::fmt;
use std::io::{BufRead, Read};

use crate::json::{Json, JsonError};

/// Upper bound of one frame line, measured on the line including its newline
/// terminator. Not adjustable by callers: the ADR freezes 64 KiB.
pub const MAX_FRAME_BYTES: usize = 64 * 1024;

/// Why a frame could not be read.
#[derive(Debug)]
pub enum FrameReadError {
    /// The line exceeded [`MAX_FRAME_BYTES`].
    TooLarge,
    /// The line was not valid UTF-8.
    InvalidUtf8,
    /// The peer closed the connection (or half-closed) with no frame pending.
    Eof,
    /// A socket IO error; check [`std::io::Error::kind`] for the timeout pair.
    Io(std::io::Error),
}

impl FrameReadError {
    /// `true` for the two "the budget expired" kinds.
    pub fn is_timeout_kind(kind: std::io::ErrorKind) -> bool {
        kind == std::io::ErrorKind::WouldBlock || kind == std::io::ErrorKind::TimedOut
    }
}

impl fmt::Display for FrameReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameReadError::TooLarge => write!(f, "frame exceeds 64 KiB"),
            FrameReadError::InvalidUtf8 => write!(f, "frame is not valid UTF-8"),
            FrameReadError::Eof => write!(f, "channel closed without a response"),
            FrameReadError::Io(error) => write!(f, "{error}"),
        }
    }
}

/// Read one newline-terminated frame.
///
/// The 64 KiB cap is measured on the line **including** its terminator, which
/// mirrors the frozen daemon rule (`line.len() > MAX_FRAME_BYTES`). Reading
/// stops at the cap instead of consuming an unbounded line, so a peer cannot
/// make the reader buffer arbitrary amounts of data.
pub fn read_frame(reader: &mut impl BufRead) -> Result<String, FrameReadError> {
    let mut buf: Vec<u8> = Vec::new();
    let mut limited = reader.take((MAX_FRAME_BYTES + 1) as u64);
    let read = limited
        .read_until(b'\n', &mut buf)
        .map_err(FrameReadError::Io)?;
    if read == 0 && buf.is_empty() {
        return Err(FrameReadError::Eof);
    }
    if buf.len() > MAX_FRAME_BYTES {
        return Err(FrameReadError::TooLarge);
    }
    let line = if buf.last() == Some(&b'\n') {
        &buf[..buf.len() - 1]
    } else {
        &buf[..]
    };
    String::from_utf8(line.to_vec()).map_err(|_| FrameReadError::InvalidUtf8)
}

/// Why a wire shell was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellError {
    NotAnObject,
    UndeclaredField,
    MissingAuth,
    AuthNotString,
    MissingRequest,
    RequestNotObject,
    MissingResponse,
    ResponseNotObject,
}

impl fmt::Display for ShellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShellError::NotAnObject => write!(f, "transport shell must be an object"),
            ShellError::UndeclaredField => write!(f, "transport shell has an undeclared field"),
            ShellError::MissingAuth => write!(f, "transport shell carries no auth token"),
            ShellError::AuthNotString => write!(f, "transport shell auth must be a string"),
            ShellError::MissingRequest => write!(f, "transport shell carries no request"),
            ShellError::RequestNotObject => write!(f, "request must be an object"),
            ShellError::MissingResponse => {
                write!(f, "transport shell carries no response object")
            }
            ShellError::ResponseNotObject => {
                write!(f, "transport shell carries no response object")
            }
        }
    }
}

impl std::error::Error for ShellError {}

const REQUEST_SHELL_FIELDS: &[&str] = &["auth", "request"];
const RESPONSE_SHELL_FIELDS: &[&str] = &["auth", "response"];

/// A parsed request shell: token plus the (object) `CommandEnvelope`.
#[derive(Debug, PartialEq)]
pub struct RequestShell<'a> {
    pub auth: &'a str,
    pub request: &'a Json,
}

/// Strict request-shell parse: exact field set `{auth, request}`, both typed.
pub fn parse_request_shell(shell: &Json) -> Result<RequestShell<'_>, ShellError> {
    let fields = object_fields(shell)?;
    for key in fields.iter().map(|(key, _)| key.as_str()) {
        if !REQUEST_SHELL_FIELDS.contains(&key) {
            return Err(ShellError::UndeclaredField);
        }
    }
    let auth = shell
        .get("auth")
        .ok_or(ShellError::MissingAuth)?
        .as_str()
        .ok_or(ShellError::AuthNotString)?;
    let request = shell.get("request").ok_or(ShellError::MissingRequest)?;
    if !request.is_object() {
        return Err(ShellError::RequestNotObject);
    }
    Ok(RequestShell { auth, request })
}

/// A parsed response shell. `auth` is optional: the daemon omits it on a
/// rejected call (and the client must not require the echo).
#[derive(Debug, PartialEq)]
pub struct ResponseShell<'a> {
    pub auth: Option<&'a str>,
    pub response: &'a Json,
}

/// Strict response-shell parse: field set ⊆ `{auth, response}`, `response`
/// required and object-typed, `auth` string-typed when present.
pub fn parse_response_shell(shell: &Json) -> Result<ResponseShell<'_>, ShellError> {
    let fields = object_fields(shell)?;
    for key in fields.iter().map(|(key, _)| key.as_str()) {
        if !RESPONSE_SHELL_FIELDS.contains(&key) {
            return Err(ShellError::UndeclaredField);
        }
    }
    let auth = match shell.get("auth") {
        Some(value) => Some(value.as_str().ok_or(ShellError::AuthNotString)?),
        None => None,
    };
    let response = shell.get("response").ok_or(ShellError::MissingResponse)?;
    if !response.is_object() {
        return Err(ShellError::ResponseNotObject);
    }
    Ok(ResponseShell { auth, response })
}

/// Encode a request shell. The envelope must be an object.
pub fn encode_request_shell(auth: &str, request: &Json) -> Result<String, ShellError> {
    if !request.is_object() {
        return Err(ShellError::RequestNotObject);
    }
    let shell = Json::Object(vec![
        ("auth".to_string(), Json::Str(auth.to_string())),
        ("request".to_string(), request.clone()),
    ]);
    Ok(shell.to_json_string())
}

/// Encode a response shell.
///
/// The `auth` echo follows the frozen PCR-002 §3.1 rule: it is emitted only
/// when the response carries **no** `error` field, so a rejected peer can
/// never learn the real token from the rejection itself.
pub fn encode_response_shell(token: &str, response: &Json) -> Result<String, ShellError> {
    if !response.is_object() {
        return Err(ShellError::ResponseNotObject);
    }
    let mut fields = Vec::new();
    if response.get("error").is_none() {
        fields.push(("auth".to_string(), Json::Str(token.to_string())));
    }
    fields.push(("response".to_string(), response.clone()));
    Ok(Json::Object(fields).to_json_string())
}

/// Why the granular incoming projection failed. Messages mirror the frozen
/// daemon wording one-to-one (`IPC_INVALID_FRAME` rejections).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportRejection {
    NotJson,
    ShellNotObject,
    NoRequest,
    RequestNotObject,
}

impl TransportRejection {
    /// The frozen daemon rejection message.
    pub fn message(&self) -> &'static str {
        match self {
            TransportRejection::NotJson => "frame is not valid JSON",
            TransportRejection::ShellNotObject => "transport shell must be an object",
            TransportRejection::NoRequest => "transport shell carries no request",
            TransportRejection::RequestNotObject => "request must be an object",
        }
    }
}

impl fmt::Display for TransportRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

/// The pieces of an incoming frame the daemon dispatch consumes, without any
/// shell-strictness the frozen daemon path does not apply (the daemon checks
/// the contract envelope, not the outer shell, for extra fields).
#[derive(Debug, PartialEq)]
pub struct IncomingRequest {
    /// `request.id` when present, exactly as sent (id typing stays a
    /// daemon-contract concern).
    pub id: Option<Json>,
    /// `auth` when present and string-typed.
    pub auth: Option<String>,
    /// The request envelope (guaranteed object).
    pub request: Json,
}

/// Granular incoming-frame projection — parse, object checks, `auth` and `id`
/// extraction. Deliberately mirrors the frozen daemon checks one-to-one so the
/// migration is behaviour-zero.
pub fn parse_incoming(frame: &str) -> Result<IncomingRequest, TransportRejection> {
    let value = Json::parse(frame).map_err(|_error: JsonError| {
        // The only JSON-level failure the daemon distinguishes is "not JSON".
        TransportRejection::NotJson
    })?;
    if value.as_object().is_none() {
        return Err(TransportRejection::ShellNotObject);
    }
    let Some(request) = value.get("request") else {
        return Err(TransportRejection::NoRequest);
    };
    if !request.is_object() {
        return Err(TransportRejection::RequestNotObject);
    }
    Ok(IncomingRequest {
        id: request.get("id").cloned(),
        auth: value.get("auth").and_then(Json::as_str).map(str::to_owned),
        request: request.clone(),
    })
}

fn object_fields(shell: &Json) -> Result<&[(String, Json)], ShellError> {
    shell.as_object().ok_or(ShellError::NotAnObject)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request_shell(auth: &str) -> Json {
        Json::Object(vec![
            ("auth".to_string(), Json::Str(auth.to_string())),
            (
                "request".to_string(),
                Json::Object(vec![("jsonrpc".to_string(), Json::Str("2.0".to_string()))]),
            ),
        ])
    }

    #[test]
    fn read_frame_round_trips_a_legal_line() {
        let mut input: &[u8] = b"{\"auth\":\"t\"}\n";
        let frame = read_frame(&mut input).expect("legal frame");
        assert_eq!(frame, "{\"auth\":\"t\"}");
    }

    #[test]
    fn read_frame_enforces_the_frozen_64_kib_cap_on_the_line() {
        // 60 KiB content + newline: fine.
        let line_60 = vec![b'x'; 60 * 1024];
        let mut input = line_60.clone();
        input.push(b'\n');
        assert!(read_frame(&mut &input[..]).is_ok());

        // Content 65535 + newline = 65536: still inside the cap.
        let mut boundary = vec![b'x'; MAX_FRAME_BYTES - 1];
        boundary.push(b'\n');
        assert!(read_frame(&mut &boundary[..]).is_ok());

        // Content 65536 + newline = 65537: one byte over the frozen cap.
        let mut over = vec![b'x'; MAX_FRAME_BYTES];
        over.push(b'\n');
        assert!(matches!(
            read_frame(&mut &over[..]),
            Err(FrameReadError::TooLarge)
        ));

        // A line far beyond the cap without a newline is also capped.
        let mut huge = vec![b'x'; MAX_FRAME_BYTES * 4];
        huge.push(b'\n');
        assert!(matches!(
            read_frame(&mut &huge[..]),
            Err(FrameReadError::TooLarge)
        ));
    }

    #[test]
    fn read_frame_rejects_non_utf8_and_reports_eof() {
        let mut input: &[u8] = b"{\"auth\":\"\xFF\xFE\"}\n";
        assert!(matches!(
            read_frame(&mut input),
            Err(FrameReadError::InvalidUtf8)
        ));
        let mut empty: &[u8] = b"";
        assert!(matches!(read_frame(&mut empty), Err(FrameReadError::Eof)));
    }

    #[test]
    fn request_shell_parse_is_exact() {
        let shell = request_shell("t0ken");
        let parsed = parse_request_shell(&shell).expect("legal shell");
        assert_eq!(parsed.auth, "t0ken");

        // Missing auth (empty shell contract breach).
        let no_auth = Json::Object(vec![("request".to_string(), Json::Object(Vec::new()))]);
        assert_eq!(parse_request_shell(&no_auth), Err(ShellError::MissingAuth));
        // Empty auth string is a value, not a breach, but the gateway treats
        // tokens as opaque strings: an empty auth simply never compares equal.
        assert!(parse_request_shell(&request_shell("")).is_ok());

        // Undeclared outer field.
        let extra = Json::Object(vec![
            ("auth".to_string(), Json::Str("t".into())),
            ("request".to_string(), Json::Object(Vec::new())),
            ("token".to_string(), Json::Str("leak".into())),
        ]);
        assert_eq!(
            parse_request_shell(&extra),
            Err(ShellError::UndeclaredField)
        );

        // Shell missing `request`.
        let missing = Json::Object(vec![("auth".to_string(), Json::Str("t".into()))]);
        assert_eq!(
            parse_request_shell(&missing),
            Err(ShellError::MissingRequest)
        );
    }

    #[test]
    fn response_shell_parse_is_exact_and_auth_is_optional() {
        let response = Json::Object(vec![("jsonrpc".to_string(), Json::Str("2.0".to_string()))]);
        let with_auth = Json::Object(vec![
            ("auth".to_string(), Json::Str("t".into())),
            ("response".to_string(), response.clone()),
        ]);
        let parsed = parse_response_shell(&with_auth).expect("legal shell");
        assert_eq!(parsed.auth, Some("t"));

        let without_auth = Json::Object(vec![("response".to_string(), response.clone())]);
        let parsed = parse_response_shell(&without_auth).expect("error shells omit auth");
        assert_eq!(parsed.auth, None);

        let missing = Json::Object(vec![("auth".to_string(), Json::Str("t".into()))]);
        assert_eq!(
            parse_response_shell(&missing),
            Err(ShellError::MissingResponse)
        );
    }

    #[test]
    fn encode_response_shell_echoes_auth_only_for_accepted_calls() {
        let success = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            ("result".to_string(), Json::Object(Vec::new())),
        ]);
        let encoded = encode_response_shell("t0ken", &success).expect("encode");
        assert_eq!(
            encoded,
            "{\"auth\":\"t0ken\",\"response\":{\"jsonrpc\":\"2.0\",\"id\":\"cid-1\",\"result\":{}}}"
        );

        let failure = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            (
                "error".to_string(),
                Json::Object(vec![(
                    "code".to_string(),
                    Json::Str("IPC_UNAUTHORIZED".into()),
                )]),
            ),
        ]);
        let encoded = encode_response_shell("t0ken", &failure).expect("encode");
        // The token must not appear anywhere in the rejection.
        assert!(!encoded.contains("t0ken"));
        assert!(encoded.starts_with("{\"response\":"));
    }

    #[test]
    fn encode_request_shell_produces_the_frozen_shape() {
        let request = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
        ]);
        let encoded = encode_request_shell("t0ken", &request).expect("encode");
        assert_eq!(
            encoded,
            "{\"auth\":\"t0ken\",\"request\":{\"jsonrpc\":\"2.0\",\"id\":\"cid-1\"}}"
        );
        // Non-object envelopes are refused.
        assert_eq!(
            encode_request_shell("t0ken", &Json::Null),
            Err(ShellError::RequestNotObject)
        );
    }

    #[test]
    fn parse_incoming_mirrors_the_frozen_daemon_checks() {
        let incoming =
            parse_incoming(r#"{"auth":"t","request":{"jsonrpc":"2.0","id":"cid-9"}}"#).expect("ok");
        assert_eq!(incoming.auth.as_deref(), Some("t"));
        assert_eq!(
            incoming.id.and_then(|id| id.as_str().map(str::to_owned)),
            Some("cid-9".to_string())
        );

        assert_eq!(parse_incoming("not json"), Err(TransportRejection::NotJson));
        assert_eq!(
            parse_incoming("[1,2]"),
            Err(TransportRejection::ShellNotObject)
        );
        assert_eq!(
            parse_incoming(r#"{"auth":"t"}"#),
            Err(TransportRejection::NoRequest)
        );
        assert_eq!(
            parse_incoming(r#"{"auth":"t","request":7}"#),
            Err(TransportRejection::RequestNotObject)
        );
        // Duplicate keys are rejected at the JSON layer, not accepted silently.
        assert_eq!(
            parse_incoming(r#"{"auth":"t","auth":"u","request":{}}"#),
            Err(TransportRejection::NotJson)
        );
    }
}
