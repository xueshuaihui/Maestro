//! ACP initialize negotiation probe for TASK-I0.1-004.
//!
//! Honesty contract (DOC-36 §Capability truth):
//! - only fields present in a real `initialize` response are `host_advertised`;
//! - no field is `host_verified` until a live session operation exercises it;
//! - Maestro never enables a capability from this spike alone.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

pub const CRATE_VERSION: &str = "0.1.0";

/// The five capability levels required by DOC-36.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityTruth {
    ProtocolDefined,
    SdkSupported,
    HostAdvertised,
    HostVerified,
    MaestroEnabled,
}

impl CapabilityTruth {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProtocolDefined => "protocol_defined",
            Self::SdkSupported => "sdk_supported",
            Self::HostAdvertised => "host_advertised",
            Self::HostVerified => "host_verified",
            Self::MaestroEnabled => "maestro_enabled",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Negotiation {
    pub requested_version: u64,
    pub negotiated_version: u64,
    pub agent_capabilities: Map<String, Value>,
    pub auth_methods: Vec<String>,
    pub unknown_extensions: Vec<String>,
}

impl Negotiation {
    /// True when the host answered with a lower version than requested.
    pub fn was_downgraded(&self) -> bool {
        self.negotiated_version < self.requested_version
    }
}

/// Known top-level keys of an ACP `initialize` result.
const KNOWN_RESULT_KEYS: [&str; 3] = ["protocolVersion", "agentCapabilities", "authMethods"];

/// Parse one raw stdio NDJSON initialize response.
pub fn parse_initialize_response(requested_version: u64, raw: &str) -> Result<Negotiation, String> {
    let envelope: Value = serde_json::from_str(raw.trim())
        .map_err(|err| format!("INITIALIZE_RESPONSE_INVALID_JSON: {err}"))?;
    if envelope.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err("INITIALIZE_RESPONSE_NOT_JSONRPC_2".to_owned());
    }
    let result = envelope
        .get("result")
        .and_then(Value::as_object)
        .ok_or_else(|| "INITIALIZE_RESPONSE_NO_RESULT".to_owned())?;
    let negotiated_version = result
        .get("protocolVersion")
        .and_then(Value::as_u64)
        .ok_or_else(|| "INITIALIZE_RESPONSE_NO_PROTOCOL_VERSION".to_owned())?;
    let agent_capabilities = result
        .get("agentCapabilities")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let auth_methods = result
        .get("authMethods")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("id").and_then(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let unknown_extensions = result
        .keys()
        .filter(|key| !KNOWN_RESULT_KEYS.contains(&key.as_str()))
        .cloned()
        .collect();

    Ok(Negotiation {
        requested_version,
        negotiated_version,
        agent_capabilities,
        auth_methods,
        unknown_extensions,
    })
}

/// Read the requested protocol version from a full request/response fixture.
pub fn requested_version_from_fixture(raw: &str) -> Result<u64, String> {
    let fixture: Value =
        serde_json::from_str(raw).map_err(|err| format!("FIXTURE_INVALID_JSON: {err}"))?;
    fixture
        .get("request")
        .and_then(|request| request.get("params"))
        .and_then(|params| params.get("protocolVersion"))
        .and_then(Value::as_u64)
        .ok_or_else(|| "FIXTURE_NO_REQUESTED_VERSION".to_owned())
}

/// Parse a full request/response fixture into a negotiation.
pub fn negotiation_from_fixture(raw: &str) -> Result<Negotiation, String> {
    let fixture: Value =
        serde_json::from_str(raw).map_err(|err| format!("FIXTURE_INVALID_JSON: {err}"))?;
    let requested = requested_version_from_fixture(raw)?;
    let response_value = fixture
        .get("response")
        .ok_or_else(|| "FIXTURE_NO_RESPONSE_LINE".to_owned())?;
    let response = match response_value {
        Value::String(line) => line.clone(),
        Value::Object(_) => response_value.to_string(),
        _ => return Err("FIXTURE_RESPONSE_UNUSABLE".to_owned()),
    };
    parse_initialize_response(requested, &response)
}

/// Build a capability snapshot that never promotes advertised to verified.
pub fn capability_snapshot(negotiation: &Negotiation) -> Value {
    let mut advertised = Map::new();
    for (key, value) in &negotiation.agent_capabilities {
        if let Some(enabled) = value.as_bool() {
            if enabled {
                advertised.insert(
                    key.clone(),
                    serde_json::json!({
                        "host_advertised": true,
                        "host_verified": false,
                        "maestro_enabled": false,
                        "status": CapabilityTruth::HostAdvertised.as_str(),
                    }),
                );
            }
        }
    }
    serde_json::json!({
        "protocol_version": negotiation.negotiated_version,
        "requested_version": negotiation.requested_version,
        "downgraded": negotiation.was_downgraded(),
        "capabilities": advertised,
        "unknown_extensions": negotiation.unknown_extensions,
        "verification_policy": "initialize-only evidence; host_verified and maestro_enabled remain false",
    })
}

/// v1 prompt lifecycle, derived from DOC-06 §7 (not host-verified).
pub fn v1_semantics_fixture() -> Value {
    serde_json::json!({
        "protocol_version": 1,
        "source": "docs/06_CLI扫描与ACP适配器方案.md §7",
        "verification": "documentation_derived_not_host_verified",
        "prompt_request": {"supports_idempotency_key": false, "supports_message_id": false},
        "prompt_response": "pending until turn end",
        "completion_signal": "final response carries stopReason",
        "session_update_state_update": false,
    })
}

/// v2 prompt lifecycle, derived from DOC-06 §7 (not host-verified).
pub fn v2_semantics_fixture() -> Value {
    serde_json::json!({
        "protocol_version": 2,
        "source": "docs/06_CLI扫描与ACP适配器方案.md §7",
        "verification": "documentation_derived_not_host_verified",
        "prompt_request": {"supports_idempotency_key": true, "supports_message_id": true},
        "prompt_response": "acknowledges insertion into session",
        "completion_signal": "session/update state_update",
        "session_update_state_update": true,
    })
}

/// Deterministic one-line build/evidence fingerprint for the Harness adapter.
pub fn print_build_info(v1_fixture: &[u8], v2_fixture: &[u8]) -> String {
    let v1 = negotiation_from_fixture(&String::from_utf8_lossy(v1_fixture))
        .expect("v1 fixture must parse");
    let v2 = negotiation_from_fixture(&String::from_utf8_lossy(v2_fixture))
        .expect("v2 fixture must parse");
    format!(
        "acp-probe {version} | fixture_v1_sha256={v1_sha} | fixture_v2_sha256={v2_sha} | requested_v1={rv1} | requested_v2={rv2} | negotiated={nv} | v2_downgraded={down} | host_verified_capabilities=0",
        version = CRATE_VERSION,
        v1_sha = hex(&Sha256::digest(v1_fixture)),
        v2_sha = hex(&Sha256::digest(v2_fixture)),
        rv1 = v1.requested_version,
        rv2 = v2.requested_version,
        nv = v1.negotiated_version,
        down = v2.was_downgraded(),
    )
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &[u8] = include_bytes!("../fixtures/initialize-v1-request-response.json");
    const V2: &[u8] = include_bytes!("../fixtures/initialize-v2-request-response.json");

    #[test]
    fn tc_015_v1_and_v2_have_independent_fixtures() {
        let a = negotiation_from_fixture(&String::from_utf8_lossy(V1)).expect("v1");
        let b = negotiation_from_fixture(&String::from_utf8_lossy(V2)).expect("v2");
        assert_eq!(a.requested_version, 1);
        assert_eq!(b.requested_version, 2);
        assert_eq!(a.negotiated_version, 1);
        assert_eq!(b.negotiated_version, 1);
        assert!(!a.was_downgraded());
        assert!(b.was_downgraded());
        assert_ne!(v1_semantics_fixture(), v2_semantics_fixture());
    }

    #[test]
    fn tc_027_capabilities_are_advertised_but_never_verified() {
        let a = negotiation_from_fixture(&String::from_utf8_lossy(V1)).expect("v1");
        let snapshot = capability_snapshot(&a);
        let capabilities = snapshot.get("capabilities").and_then(Value::as_object).expect("map");
        assert!(!capabilities.is_empty());
        for (name, entry) in capabilities {
            let entry = entry.as_object().unwrap_or_else(|| panic!("{name}: object"));
            assert_eq!(entry.get("status").and_then(Value::as_str), Some("host_advertised"));
            assert_eq!(entry.get("host_verified").and_then(Value::as_bool), Some(false));
            assert_eq!(entry.get("maestro_enabled").and_then(Value::as_bool), Some(false));
        }
    }

    #[test]
    fn unknown_extensions_are_recorded_not_promoted() {
        let raw = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"futureFlag":true},"mystery":{"x":1}}}"#;
        let negotiation = parse_initialize_response(1, raw).expect("parse");
        assert_eq!(negotiation.unknown_extensions, vec!["mystery".to_owned()]);
        let snapshot = capability_snapshot(&negotiation);
        let capabilities = snapshot.get("capabilities").and_then(Value::as_object).expect("map");
        assert!(capabilities.contains_key("futureFlag"));
        assert!(!capabilities.contains_key("mystery"));
    }

    #[test]
    fn malformed_responses_are_rejected_with_stable_codes() {
        assert!(parse_initialize_response(1, "not json").unwrap_err().contains("INVALID_JSON"));
        assert!(parse_initialize_response(1, r#"{"jsonrpc":"2.0","id":1}"#)
            .unwrap_err()
            .contains("NO_RESULT"));
        assert!(parse_initialize_response(1, r#"{"jsonrpc":"1.0","id":1,"result":{}}"#)
            .unwrap_err()
            .contains("NOT_JSONRPC_2"));
    }

    #[test]
    fn build_info_reports_negotiated_version() {
        let line = print_build_info(V1, V2);
        assert!(line.contains("negotiated=1"), "{line}");
        assert!(line.contains("v2_downgraded=true"), "{line}");
        assert!(line.contains("host_verified_capabilities=0"), "{line}");
    }
}
