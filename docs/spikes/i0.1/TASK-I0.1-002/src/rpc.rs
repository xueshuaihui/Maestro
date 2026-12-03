//! JSON-RPC 2.0 envelope types mirroring `contracts/ipc.schema.json` 1.4.0.
//!
//! The Spike does not modify the shared contract; these structs are a *consumer*
//! implementation used to prove that the wire shape is implementable as written,
//! and to surface gaps as evidence.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `contract_version` advertised by the Spike; must stay in sync with `contracts/`.
pub const CONTRACT_VERSION: &str = "1.4.0";
/// Spike product version; the Spike is not a product release.
pub const PRODUCT_VERSION: &str = "0.1.0-spike";

/// Stable string error codes used by this Spike.
///
/// `contracts/ipc.schema.json#/$defs/Error.code` is a free-form string, so the Spike
/// fixes its own vocabulary and records the observation that no shared enum exists.
pub mod codes {
    pub const UNAUTHENTICATED: &str = "UNAUTHENTICATED";
    pub const TOKEN_EXPIRED: &str = "TOKEN_EXPIRED";
    pub const FORBIDDEN_PEER: &str = "FORBIDDEN_PEER";
    pub const METHOD_NOT_FOUND: &str = "METHOD_NOT_FOUND";
    pub const INVALID_REQUEST: &str = "INVALID_REQUEST";
    pub const INTERNAL: &str = "INTERNAL";
}

/// `ipc.schema.json#/$defs/CommandEnvelope`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub jsonrpc: String,
    pub id: Value,
    pub method: String,
    #[serde(default)]
    pub params: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract_version: Option<String>,
}

impl Request {
    pub fn new(id: i64, method: &str, params: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: Value::from(id),
            method: method.to_string(),
            params,
            contract_version: Some(CONTRACT_VERSION.to_string()),
        }
    }
}

/// Server-initiated stream frame.
///
/// `contracts/events.yaml` defines `EventEnvelope` but no notification wrapper, so the
/// Spike uses a JSON-RPC notification carrying the envelope in `params`. Recorded as a
/// contract gap in `evidence/summary.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub jsonrpc: String,
    pub method: String,
    pub params: Value,
}

impl Notification {
    pub fn event(envelope: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            method: "event".to_string(),
            params: envelope,
        }
    }
}

/// `ipc.schema.json#/$defs/SuccessResponse`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuccessResponse {
    pub jsonrpc: String,
    pub id: Value,
    pub result: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract_version: Option<String>,
}

impl SuccessResponse {
    pub fn new(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result,
            contract_version: Some(CONTRACT_VERSION.to_string()),
        }
    }
}

/// `ipc.schema.json#/$defs/Error`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
}

impl ErrorBody {
    pub fn new(code: &str, message: &str, retryable: bool) -> Self {
        Self {
            code: code.to_string(),
            message: message.to_string(),
            details: None,
            retryable,
            correlation_id: None,
        }
    }

    pub fn with_correlation(mut self, correlation_id: &str) -> Self {
        self.correlation_id = Some(correlation_id.to_string());
        self
    }
}

/// `ipc.schema.json#/$defs/ErrorResponse`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub jsonrpc: String,
    pub id: Value,
    pub error: ErrorBody,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract_version: Option<String>,
}

impl ErrorResponse {
    pub fn new(id: Value, error: ErrorBody) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            error,
            contract_version: Some(CONTRACT_VERSION.to_string()),
        }
    }
}

/// Serialize one frame as a single NDJSON line.
///
/// Framing is transport-level and unspecified by `contracts/`; NDJSON was chosen for the
/// Spike because it is stream-safe, trivially inspectable and needs no length prefix.
pub fn encode_frame<T: Serialize>(value: &T) -> serde_json::Result<String> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    Ok(line)
}

/// `ipc.schema.json#/$defs/SystemStatus` for a Spike daemon with no database.
pub fn system_status() -> Value {
    serde_json::json!({
        "daemon_state": "ready",
        "db_state": "not_applicable_spike",
        "active_runs": 0,
        "scan_state": "idle"
    })
}

/// `ipc.schema.json#/$defs/VersionInfo`.
pub fn version_info() -> Value {
    serde_json::json!({
        "product_version": PRODUCT_VERSION,
        "contract_version": CONTRACT_VERSION
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trips_without_null_params() {
        let req = Request::new(7, "system.getVersion", serde_json::json!({}));
        let line = encode_frame(&req).expect("encode");
        assert!(line.ends_with('\n'));
        let back: Request = serde_json::from_str(line.trim_end()).expect("decode");
        assert_eq!(back.id, Value::from(7));
        assert_eq!(back.method, "system.getVersion");
    }

    #[test]
    fn version_info_matches_contract_required_fields() {
        let v = version_info();
        assert_eq!(v["product_version"], PRODUCT_VERSION);
        assert_eq!(v["contract_version"], CONTRACT_VERSION);
    }

    #[test]
    fn error_body_carries_retryable_flag() {
        let e = ErrorBody::new(codes::UNAUTHENTICATED, "missing token", false);
        assert!(!e.retryable);
        assert!(e.correlation_id.is_none());
    }
}
