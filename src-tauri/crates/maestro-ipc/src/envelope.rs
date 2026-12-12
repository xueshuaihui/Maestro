//! Contract envelope validation (JSON-RPC 2.0 over the transport shell).
//!
//! Field sets come from `contracts/ipc.schema.json`
//! (`$defs/CommandEnvelope|SuccessResponse|ErrorResponse`), all of which are
//! `additionalProperties: false`. Validation is therefore **exact field-set
//! equality**: any undeclared field rejects the whole envelope. The wording of
//! every rejection mirrors the frozen desktop supervisor checks one-to-one, so
//! migrating the desktop onto this module is behaviour-zero.

use std::fmt;

use crate::json::Json;

/// `CommandEnvelope` — the only declared request fields.
pub const COMMAND_ENVELOPE_FIELDS: &[&str] =
    &["jsonrpc", "id", "method", "params", "contract_version"];
/// `SuccessResponse|ErrorResponse` — the only declared response fields.
pub const RESPONSE_ENVELOPE_FIELDS: &[&str] =
    &["jsonrpc", "id", "result", "error", "contract_version"];
/// The `error` member of an `ErrorResponse`.
pub const RESPONSE_ERROR_FIELDS: &[&str] =
    &["code", "message", "retryable", "details", "correlation_id"];

/// Why an envelope was rejected. `Display` texts are the frozen supervisor
/// messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeError {
    NotAnObject,
    UndeclaredField,
    JsonrpcVersion,
    IdMismatch,
    ContractVersionType,
    ResultErrorExclusive,
    ErrorNotObject,
    ErrorUndeclaredField,
}

impl fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EnvelopeError::NotAnObject => write!(f, "envelope must be an object"),
            EnvelopeError::UndeclaredField => write!(f, "undeclared envelope field"),
            EnvelopeError::JsonrpcVersion => write!(f, "jsonrpc must be \"2.0\""),
            EnvelopeError::IdMismatch => write!(f, "response id does not match the request"),
            EnvelopeError::ContractVersionType => {
                write!(f, "contract_version must be a string")
            }
            EnvelopeError::ResultErrorExclusive => {
                write!(f, "response must carry exactly one of result and error")
            }
            EnvelopeError::ErrorNotObject => write!(f, "error must be an object"),
            EnvelopeError::ErrorUndeclaredField => {
                write!(f, "error has an undeclared field")
            }
        }
    }
}

impl std::error::Error for EnvelopeError {}

/// Validate a `CommandEnvelope`: object, exact field set, `jsonrpc == "2.0"`.
/// `id`/`method`/`params` typing stays a daemon-contract concern (the frozen
/// daemon answers with `IPC_INVALID_ARGUMENT`, not `IPC_INVALID_FRAME`, there).
pub fn validate_command_envelope(request: &Json) -> Result<(), EnvelopeError> {
    let fields = request.as_object().ok_or(EnvelopeError::NotAnObject)?;
    if fields
        .iter()
        .any(|(key, _)| !COMMAND_ENVELOPE_FIELDS.contains(&key.as_str()))
    {
        return Err(EnvelopeError::UndeclaredField);
    }
    if request.get("jsonrpc").and_then(Json::as_str) != Some("2.0") {
        return Err(EnvelopeError::JsonrpcVersion);
    }
    Ok(())
}

/// A daemon-reported RPC error with the frozen supervisor defaults applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcErrorInfo {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub correlation_id: Option<String>,
}

/// What a validated response envelope carries.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// `SuccessResponse.result`.
    Success(Json),
    /// `ErrorResponse.error`.
    Error(RpcErrorInfo),
}

/// Validate a response envelope against the request id, in the exact order the
/// frozen desktop supervisor validates it: undeclared fields, `jsonrpc`,
/// id echo, `contract_version` typing, result/error exclusivity, then the
/// error member itself.
pub fn validate_response_envelope(
    response: &Json,
    expected_id: &str,
) -> Result<Reply, EnvelopeError> {
    let fields = response.as_object().ok_or(EnvelopeError::NotAnObject)?;
    if fields
        .iter()
        .any(|(key, _)| !RESPONSE_ENVELOPE_FIELDS.contains(&key.as_str()))
    {
        return Err(EnvelopeError::UndeclaredField);
    }
    if response.get("jsonrpc").and_then(Json::as_str) != Some("2.0") {
        return Err(EnvelopeError::JsonrpcVersion);
    }
    if response.get("id").and_then(Json::as_str) != Some(expected_id) {
        return Err(EnvelopeError::IdMismatch);
    }
    if let Some(version) = response.get("contract_version") {
        if version.as_str().is_none() {
            return Err(EnvelopeError::ContractVersionType);
        }
    }
    let has_error = response.get("error").is_some();
    let has_result = response.get("result").is_some();
    if has_error == has_result {
        return Err(EnvelopeError::ResultErrorExclusive);
    }
    if has_error {
        let error = response
            .get("error")
            .and_then(Json::as_object)
            .ok_or(EnvelopeError::ErrorNotObject)?;
        if error
            .iter()
            .any(|(key, _)| !RESPONSE_ERROR_FIELDS.contains(&key.as_str()))
        {
            return Err(EnvelopeError::ErrorUndeclaredField);
        }
        return Ok(Reply::Error(RpcErrorInfo {
            code: response
                .get("error")
                .and_then(|error| error.get("code"))
                .and_then(Json::as_str)
                .unwrap_or("IPC_ERROR")
                .to_string(),
            message: response
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(Json::as_str)
                .unwrap_or("daemon rejected the call")
                .to_string(),
            retryable: response
                .get("error")
                .and_then(|error| error.get("retryable"))
                .and_then(Json::as_bool)
                .unwrap_or(false),
            correlation_id: response
                .get("error")
                .and_then(|error| error.get("correlation_id"))
                .and_then(Json::as_str)
                .map(str::to_owned),
        }));
    }
    Ok(Reply::Success(
        response
            .get("result")
            .cloned()
            .expect("exactly one result was checked above"),
    ))
}

/// Build a `SuccessResponse` envelope (contract_version as the daemon does).
pub fn success_envelope(id: &Json, result: Json, contract_version: &str) -> Json {
    Json::Object(vec![
        ("jsonrpc".to_string(), Json::Str("2.0".to_string())),
        ("id".to_string(), id.clone()),
        ("result".to_string(), result),
        (
            "contract_version".to_string(),
            Json::Str(contract_version.to_string()),
        ),
    ])
}

/// Build an `ErrorResponse` envelope. `correlation_id` is included only when
/// present, exactly like the frozen daemon builder.
pub fn error_envelope(
    id: &Json,
    code: &str,
    message: &str,
    retryable: bool,
    correlation_id: Option<&str>,
) -> Json {
    let mut error = Vec::new();
    error.push(("code".to_string(), Json::Str(code.to_string())));
    error.push(("message".to_string(), Json::Str(message.to_string())));
    error.push(("retryable".to_string(), Json::Bool(retryable)));
    if let Some(correlation_id) = correlation_id {
        error.push((
            "correlation_id".to_string(),
            Json::Str(correlation_id.to_string()),
        ));
    }
    Json::Object(vec![
        ("jsonrpc".to_string(), Json::Str("2.0".to_string())),
        ("id".to_string(), id.clone()),
        ("error".to_string(), Json::Object(error)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command_envelope() -> Json {
        Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            ("method".to_string(), Json::Str("cli.healthCheck".into())),
            ("params".to_string(), Json::Object(Vec::new())),
        ])
    }

    #[test]
    fn accepts_a_legal_command_envelope() {
        assert_eq!(validate_command_envelope(&command_envelope()), Ok(()));
    }

    #[test]
    fn rejects_undeclared_fields_and_wrong_version() {
        let mut leak = command_envelope();
        if let Json::Object(fields) = &mut leak {
            fields.push(("token".to_string(), Json::Str("leak".into())));
        }
        assert_eq!(
            validate_command_envelope(&leak),
            Err(EnvelopeError::UndeclaredField)
        );
        assert_eq!(
            validate_command_envelope(&Json::Object(vec![(
                "jsonrpc".to_string(),
                Json::Str("1.0".into())
            )])),
            Err(EnvelopeError::JsonrpcVersion)
        );
        assert_eq!(
            validate_command_envelope(&Json::Array(Vec::new())),
            Err(EnvelopeError::NotAnObject)
        );
    }

    #[test]
    fn response_validation_requires_result_xor_error() {
        let success = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            ("result".to_string(), Json::Object(Vec::new())),
            ("contract_version".to_string(), Json::Str("1.6.0".into())),
        ]);
        match validate_response_envelope(&success, "cid-1") {
            Ok(Reply::Success(result)) => assert!(result.is_object()),
            other => panic!("expected success, got {other:?}"),
        }

        // Both members present.
        let both = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            ("result".to_string(), Json::Null),
            ("error".to_string(), Json::Object(Vec::new())),
        ]);
        assert_eq!(
            validate_response_envelope(&both, "cid-1"),
            Err(EnvelopeError::ResultErrorExclusive)
        );

        // Neither member present.
        let neither = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
        ]);
        assert_eq!(
            validate_response_envelope(&neither, "cid-1"),
            Err(EnvelopeError::ResultErrorExclusive)
        );
    }

    #[test]
    fn response_validation_checks_id_echo_and_contract_version_typing() {
        let base = |version: Json, id: &str| {
            Json::Object(vec![
                ("jsonrpc".to_string(), Json::Str("2.0".into())),
                ("id".to_string(), Json::Str(id.into())),
                ("result".to_string(), Json::Null),
                ("contract_version".to_string(), version),
            ])
        };
        assert_eq!(
            validate_response_envelope(&base(Json::UInt(7), "cid-1"), "cid-1"),
            Err(EnvelopeError::ContractVersionType)
        );
        // An absent contract_version stays legal (additive field).
        let absent = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            ("result".to_string(), Json::Null),
        ]);
        assert!(validate_response_envelope(&absent, "cid-1").is_ok());
        // Wrong id echo.
        assert_eq!(
            validate_response_envelope(&base(Json::Str("1.6.0".into()), "cid-2"), "cid-1"),
            Err(EnvelopeError::IdMismatch)
        );
    }

    #[test]
    fn error_extraction_applies_the_frozen_defaults() {
        let minimal = Json::Object(vec![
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
        match validate_response_envelope(&minimal, "cid-1") {
            Ok(Reply::Error(info)) => {
                assert_eq!(info.code, "IPC_UNAUTHORIZED");
                assert_eq!(info.message, "daemon rejected the call");
                assert!(!info.retryable);
                assert_eq!(info.correlation_id, None);
            }
            other => panic!("expected rpc error, got {other:?}"),
        }

        let undeclared = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            (
                "error".to_string(),
                Json::Object(vec![("secret".to_string(), Json::Str("x".into()))]),
            ),
        ]);
        assert_eq!(
            validate_response_envelope(&undeclared, "cid-1"),
            Err(EnvelopeError::ErrorUndeclaredField)
        );

        let not_object = Json::Object(vec![
            ("jsonrpc".to_string(), Json::Str("2.0".into())),
            ("id".to_string(), Json::Str("cid-1".into())),
            ("error".to_string(), Json::Str("boom".into())),
        ]);
        assert_eq!(
            validate_response_envelope(&not_object, "cid-1"),
            Err(EnvelopeError::ErrorNotObject)
        );
    }

    #[test]
    fn builders_match_the_frozen_daemon_shape() {
        let error = error_envelope(
            &Json::Str("cid-1".into()),
            "IPC_FRAME_TOO_LARGE",
            "frame exceeds 64 KiB",
            false,
            None,
        );
        assert_eq!(
            error.to_json_string(),
            "{\"jsonrpc\":\"2.0\",\"id\":\"cid-1\",\"error\":{\"code\":\"IPC_FRAME_TOO_LARGE\",\"message\":\"frame exceeds 64 KiB\",\"retryable\":false}}"
        );
        let error = error_envelope(
            &Json::UInt(0),
            "IPC_UNAUTHORIZED",
            "transport token rejected",
            false,
            None,
        );
        assert!(error
            .to_json_string()
            .starts_with("{\"jsonrpc\":\"2.0\",\"id\":0,"));
        let success = success_envelope(
            &Json::Str("cid-1".into()),
            Json::Object(Vec::new()),
            "1.6.0",
        );
        assert!(Json::parse(&success.to_json_string()).is_ok());
    }
}
