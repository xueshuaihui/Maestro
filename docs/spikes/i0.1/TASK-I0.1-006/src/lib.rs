//! TASK-I0.1-006 — multi-session concurrency isolation probe evidence loader.
//!
//! Reads the frozen fixtures (`fixtures/isolation-matrix.json`,
//! `fixtures/concurrency-observations.json`), enforces the honest matrix
//! (SC-01/SC-02/SC-03 are all Unknown; proxy-layer id correlation and
//! request-level error isolation are not real Session evidence), and produces
//! deterministic evidence for `--print-evidence`. No timestamps, sorted keys,
//! no secrets and no fabricated events.

use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

pub const EXPECTED_SUPPORTED: u64 = 0;
pub const EXPECTED_UNSUPPORTED: u64 = 0;
pub const EXPECTED_UNKNOWN: u64 = 3;
pub const EXPECTED_ENTRY_COUNT: u64 = 3;
pub const NEGOTIATED_PROTOCOL_VERSION: u64 = 1;
pub const EXPECTED_TASK_ID: &str = "TASK-I0.1-006";

/// Status values allowed in the isolation matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Status {
    Supported,
    Unsupported,
    Unknown,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Supported => "Supported",
            Status::Unsupported => "Unsupported",
            Status::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct MatrixEntry {
    pub id: String,
    pub acceptance_ref: String,
    pub name: String,
    pub status: Status,
    #[serde(default)]
    pub proxy_layer_id_correlation: Option<String>,
    #[serde(default)]
    pub session_update: Option<String>,
    #[serde(default)]
    pub error_code: Option<i64>,
    #[serde(default)]
    pub request_level_isolation: Option<String>,
    #[serde(default)]
    pub session_level_isolation: Option<String>,
    #[serde(default)]
    pub error_codes: Option<Vec<i64>>,
    #[serde(default)]
    pub ids_exact_match: Option<bool>,
    #[serde(default)]
    pub permission_events: Option<String>,
    pub failure_behavior: String,
    pub evidence_ref: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Counts {
    pub supported: u64,
    pub unsupported: u64,
    pub unknown: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IsolationMatrix {
    pub schema: String,
    pub task_id: String,
    pub claim_id: String,
    pub aggregation_rule: String,
    pub rule: String,
    pub counts: Counts,
    pub entries: Vec<MatrixEntry>,
}

/// Validation error for an isolation matrix or its observation fixture.
#[derive(Debug, PartialEq, Eq)]
pub struct ValidationError(pub String);

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "isolation matrix validation failed: {}", self.0)
    }
}

impl std::error::Error for ValidationError {}

/// Return a matrix entry by id, panicking only in test/evidence code that
/// requires a frozen id to exist.
pub fn entry<'a>(matrix: &'a IsolationMatrix, id: &str) -> &'a MatrixEntry {
    matrix
        .entries
        .iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("missing matrix entry {id}"))
}

/// Aggregate entry statuses into counts.
pub fn aggregate_counts(entries: &[MatrixEntry]) -> Counts {
    let mut counts = Counts {
        supported: 0,
        unsupported: 0,
        unknown: 0,
    };
    for entry in entries {
        match entry.status {
            Status::Supported => counts.supported += 1,
            Status::Unsupported => counts.unsupported += 1,
            Status::Unknown => counts.unknown += 1,
        }
    }
    counts
}

/// Validate the frozen honesty invariants: exactly three SC entries, all
/// Unknown, no promotion of id correlation or request-level isolation to a
/// real Host Session verdict.
pub fn validate_matrix(matrix: &IsolationMatrix) -> Result<(), ValidationError> {
    if matrix.schema != "isolation-matrix/1" {
        return Err(ValidationError(format!(
            "unexpected schema {:?}",
            matrix.schema
        )));
    }
    if matrix.task_id != EXPECTED_TASK_ID {
        return Err(ValidationError(format!(
            "unexpected task_id {:?}",
            matrix.task_id
        )));
    }
    if matrix.claim_id.trim().is_empty() || matrix.aggregation_rule.trim().is_empty() {
        return Err(ValidationError(
            "claim_id and aggregation_rule must be non-empty".into(),
        ));
    }
    if !matrix.rule.contains("Unknown") || !matrix.rule.to_lowercase().contains("id") {
        return Err(ValidationError(
            "rule must forbid Unknown -> Supported/PASS and id-correlation -> real session routing".into(),
        ));
    }

    if matrix.entries.len() as u64 != EXPECTED_ENTRY_COUNT {
        return Err(ValidationError(format!(
            "expected {EXPECTED_ENTRY_COUNT} entries, found {}",
            matrix.entries.len()
        )));
    }
    let ids: Vec<&str> = matrix.entries.iter().map(|e| e.id.as_str()).collect();
    if ids != ["SC-01", "SC-02", "SC-03"] {
        return Err(ValidationError(format!(
            "entries must be exactly SC-01/SC-02/SC-03, found {ids:?}"
        )));
    }

    let expected = Counts {
        supported: EXPECTED_SUPPORTED,
        unsupported: EXPECTED_UNSUPPORTED,
        unknown: EXPECTED_UNKNOWN,
    };
    let declared = &matrix.counts;
    let aggregated = aggregate_counts(&matrix.entries);
    if *declared != aggregated {
        return Err(ValidationError(format!(
            "declared counts {declared:?} do not match aggregated counts {aggregated:?}"
        )));
    }
    if aggregated != expected {
        return Err(ValidationError(format!(
            "counts must aggregate to 0/0/3 Unknown; found {aggregated:?}. Auth failures, id correlation and request-level isolation never make a Supported entry"
        )));
    }
    if matrix
        .entries
        .iter()
        .any(|e| e.status != Status::Unknown)
    {
        return Err(ValidationError(
            "all isolation entries must stay Unknown; id correlation, request-level isolation and NOT_OBSERVED events cannot be promoted".into(),
        ));
    }

    for entry in &matrix.entries {
        if entry.acceptance_ref.trim().is_empty()
            || entry.name.trim().is_empty()
            || entry.failure_behavior.trim().is_empty()
        {
            return Err(ValidationError(format!(
                "entry {} must have acceptance_ref, name and failure_behavior",
                entry.id
            )));
        }
        if !entry
            .evidence_ref
            .starts_with("fixtures/concurrency-observations.json#")
            || !entry.evidence_ref.contains("evidence/result.json")
        {
            return Err(ValidationError(format!(
                "entry {} evidence_ref must point into concurrency-observations.json and evidence/result.json, found {}",
                entry.id, entry.evidence_ref
            )));
        }
    }

    let sc01 = entry(matrix, "SC-01");
    if sc01.acceptance_ref != "AC-01"
        || sc01.proxy_layer_id_correlation.as_deref() != Some("OBSERVED")
        || sc01.session_update.as_deref() != Some("NOT_OBSERVED")
        || sc01.error_code.is_some()
    {
        return Err(ValidationError(
            "SC-01 must be Unknown with proxy id correlation OBSERVED, session_update NOT_OBSERVED and error_code null".into(),
        ));
    }

    let sc02 = entry(matrix, "SC-02");
    if sc02.acceptance_ref != "AC-02"
        || sc02.request_level_isolation.as_deref() != Some("OBSERVED")
        || sc02.session_level_isolation.as_deref() != Some("Unknown")
        || sc02.ids_exact_match != Some(true)
    {
        return Err(ValidationError(
            "SC-02 must be Unknown with request-level OBSERVED, session-level Unknown and exact id match".into(),
        ));
    }
    let codes = sc02.error_codes.as_ref().ok_or_else(|| {
        ValidationError("SC-02 must list -32602/-32601/-32603 error_codes".into())
    })?;
    for code in [-32602_i64, -32601, -32603] {
        if !codes.contains(&code) {
            return Err(ValidationError(format!(
                "SC-02 error_codes must contain {code}"
            )));
        }
    }

    let sc03 = entry(matrix, "SC-03");
    if sc03.acceptance_ref != "AC-03"
        || sc03.permission_events.as_deref() != Some("NOT_OBSERVED")
        || sc03.error_code.is_some()
    {
        return Err(ValidationError(
            "SC-03 must be Unknown with permission_events NOT_OBSERVED and error_code null".into(),
        ));
    }

    Ok(())
}

fn string_vec<'a>(obs: &'a Value, pointer: &str) -> Result<Vec<&'a str>, String> {
    let array = obs
        .pointer(pointer)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing or non-array value at {pointer}"))?;
    array
        .iter()
        .map(|v| {
            v.as_str()
                .ok_or_else(|| format!("non-string value at {pointer}"))
        })
        .collect()
}

fn id_array(obs: &Value, pointer: &str) -> Result<Vec<u64>, String> {
    let array = obs
        .pointer(pointer)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing or non-array ids at {pointer}"))?;
    array
        .iter()
        .map(|v| {
            v.as_u64()
                .ok_or_else(|| format!("non-numeric id at {pointer}"))
        })
        .collect()
}

fn check_ids(obs: &Value, base: &str, expected: &[u64]) -> Result<(), String> {
    let request_ids = id_array(obs, &format!("{base}/request_ids"))?;
    let ids_returned = id_array(obs, &format!("{base}/ids_returned"))?;
    if request_ids != expected || ids_returned != expected {
        return Err(format!(
            "{base}: request_ids {request_ids:?} and ids_returned {ids_returned:?} must both be {expected:?}"
        ));
    }
    Ok(())
}

/// Validate the frozen observation fixture's honesty-critical shape.
pub fn validate_observations(obs: &Value) -> Result<(), String> {
    if !obs.is_object() {
        return Err("concurrency-observations.json must be a JSON object".into());
    }
    let keys = string_vec(obs, "/initialize/result_summary/keys")?;
    if keys != vec!["agentCapabilities", "authMethods", "protocolVersion"] {
        return Err(format!("unexpected initialize result keys {keys:?}"));
    }
    if obs
        .pointer("/initialize/result_summary/protocol_version")
        .and_then(Value::as_u64)
        != Some(NEGOTIATED_PROTOCOL_VERSION)
    {
        return Err("initialize protocol_version must be 1".into());
    }
    let auth_methods = string_vec(obs, "/initialize/result_summary/auth_methods")?;
    if auth_methods != vec!["iOA", "external", "internal", "selfhosted"] {
        return Err(format!("unexpected auth_methods {auth_methods:?}"));
    }

    check_ids(obs, "/scenarios/scenario_a", &[10, 11, 12])?;
    check_ids(obs, "/scenarios/scenario_b", &[20, 21, 22, 23])?;
    check_ids(obs, "/scenarios/scenario_c", &[30, 31, 32])?;
    check_ids(obs, "/scenarios/scenario_d/round2", &[60, 61, 62])?;
    check_ids(obs, "/scenarios/scenario_d/round3", &[70, 71, 72])?;

    let update_events = obs
        .pointer("/spontaneous_events/session_update")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing spontaneous_events.session_update array".to_string())?;
    let permission_events = obs
        .pointer("/spontaneous_events/session_request_permission")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing spontaneous_events.session_request_permission array".to_string())?;
    if !update_events.is_empty() || !permission_events.is_empty() {
        return Err("spontaneous event arrays must stay empty (NOT_OBSERVED)".into());
    }
    for key in ["session_update", "session_request_permission"] {
        let pointer = format!("/spontaneous_events/counts/{key}");
        if obs.pointer(&pointer).and_then(Value::as_u64) != Some(0) {
            return Err(format!("{pointer} must be 0"));
        }
    }

    if obs
        .pointer("/phase_f_restart/initialize/protocol_version")
        .and_then(Value::as_u64)
        != Some(NEGOTIATED_PROTOCOL_VERSION)
    {
        return Err("Phase F restart initialize protocol_version must be 1".into());
    }
    if obs
        .pointer("/phase_f_restart/session_new/error/code")
        .and_then(Value::as_i64)
        != Some(-32000)
    {
        return Err("Phase F session_new must stay blocked with -32000".into());
    }

    Ok(())
}

/// Load and parse both fixtures from a directory (normally
/// `CARGO_MANIFEST_DIR/fixtures`).
pub fn load_fixtures(fixtures_dir: &Path) -> Result<(IsolationMatrix, Value), String> {
    let matrix_path = fixtures_dir.join("isolation-matrix.json");
    let obs_path = fixtures_dir.join("concurrency-observations.json");

    let matrix_bytes = fs::read(&matrix_path)
        .map_err(|e| format!("failed to read {}: {e}", matrix_path.display()))?;
    let obs_bytes =
        fs::read(&obs_path).map_err(|e| format!("failed to read {}: {e}", obs_path.display()))?;

    let matrix: IsolationMatrix = serde_json::from_slice(&matrix_bytes)
        .map_err(|e| format!("failed to parse isolation-matrix.json: {e}"))?;
    let observations: Value = serde_json::from_slice(&obs_bytes)
        .map_err(|e| format!("failed to parse concurrency-observations.json: {e}"))?;

    validate_matrix(&matrix).map_err(|e| e.to_string())?;
    validate_observations(&observations)?;
    Ok((matrix, observations))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Build the deterministic evidence object (sorted keys, no timestamps).
pub fn build_evidence(matrix: &IsolationMatrix, matrix_bytes: &[u8], obs_bytes: &[u8]) -> Value {
    let entries: Vec<Value> = matrix
        .entries
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "acceptance_ref": e.acceptance_ref,
                "name": e.name,
                "status": e.status.as_str(),
                "proxy_layer_id_correlation": e.proxy_layer_id_correlation,
                "session_update": e.session_update,
                "error_code": e.error_code,
                "request_level_isolation": e.request_level_isolation,
                "session_level_isolation": e.session_level_isolation,
                "error_codes": e.error_codes,
                "ids_exact_match": e.ids_exact_match,
                "permission_events": e.permission_events,
                "failure_behavior": e.failure_behavior,
                "evidence_ref": e.evidence_ref,
            })
        })
        .collect();

    json!({
        "negotiated_protocol_version": NEGOTIATED_PROTOCOL_VERSION,
        "negotiation_source": "initialize_response (fixtures/concurrency-observations.json#initialize)",
        "counts": {
            "supported": matrix.counts.supported,
            "unsupported": matrix.counts.unsupported,
            "unknown": matrix.counts.unknown,
        },
        "entries": entries,
        "isolation_matrix_sha256": sha256_hex(matrix_bytes),
        "concurrency_observations_sha256": sha256_hex(obs_bytes),
        "evidence_digest": sha256_hex([matrix_bytes, obs_bytes].concat().as_slice()),
    })
}

/// Render evidence as deterministic JSON (compact, sorted keys — serde_json's
/// default Map is a BTreeMap, so key order is stable without timestamps).
pub fn render_evidence(evidence: &Value) -> String {
    let mut sorted = Map::new();
    if let Value::Object(obj) = evidence {
        for (k, v) in obj {
            sorted.insert(k.clone(), sort_value(v));
        }
    }
    Value::Object(sorted).to_string()
}

fn sort_value(value: &Value) -> Value {
    match value {
        Value::Object(obj) => {
            let mut sorted = Map::new();
            for (k, v) in obj {
                sorted.insert(k.clone(), sort_value(v));
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(sort_value).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
    }

    fn load_real() -> (IsolationMatrix, Vec<u8>, Vec<u8>, Value) {
        let dir = fixtures_dir();
        let matrix_bytes = fs::read(dir.join("isolation-matrix.json")).unwrap();
        let obs_bytes = fs::read(dir.join("concurrency-observations.json")).unwrap();
        let matrix: IsolationMatrix = serde_json::from_slice(&matrix_bytes).unwrap();
        let observations: Value = serde_json::from_slice(&obs_bytes).unwrap();
        (matrix, matrix_bytes, obs_bytes, observations)
    }

    #[test]
    fn tc_014_host_binding_isolation_stays_unknown() {
        // TC-014: Host Binding isolation (different CLI must not reuse a Host
        // Session ID). Four concurrent batches correlate JSON-RPC ids exactly,
        // but auth blocks every session and session/update was NOT_OBSERVED.
        let (matrix, matrix_bytes, obs_bytes, obs) = load_real();
        let sc01 = entry(&matrix, "SC-01");
        assert_eq!(sc01.status, Status::Unknown);
        assert_eq!(sc01.acceptance_ref, "AC-01");
        assert_eq!(sc01.proxy_layer_id_correlation.as_deref(), Some("OBSERVED"));
        assert_eq!(sc01.session_update.as_deref(), Some("NOT_OBSERVED"));
        assert_eq!(sc01.error_code, None);
        assert!(sc01.failure_behavior.contains("代理层"));
        assert!(sc01.failure_behavior.contains("不能声称真实路由已验证"));

        assert_eq!(
            obs.pointer("/spontaneous_events/counts/session_update")
                .and_then(Value::as_u64),
            Some(0)
        );
        let evidence = build_evidence(&matrix, &matrix_bytes, &obs_bytes);
        let evidence_sc01 = evidence["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == "SC-01")
            .unwrap();
        assert_eq!(evidence_sc01["status"], "Unknown");
        assert_eq!(evidence_sc01["proxy_layer_id_correlation"], "OBSERVED");
        assert_eq!(evidence_sc01["session_update"], "NOT_OBSERVED");
        assert!(evidence_sc01["error_code"].is_null());
        // Id correlation must never be promoted to a real Host Session verdict.
        assert!(matrix
            .entries
            .iter()
            .all(|e| e.status == Status::Unknown));
    }

    #[test]
    fn tc_041_event_duplicate_not_fabricated() {
        // TC-041: duplicate host events must not repeat state transitions.
        // No session/request_permission or session/update event ever arrived,
        // so no duplicate-event success may be fabricated.
        let (matrix, matrix_bytes, obs_bytes, obs) = load_real();
        let sc03 = entry(&matrix, "SC-03");
        assert_eq!(sc03.status, Status::Unknown);
        assert_eq!(sc03.acceptance_ref, "AC-03");
        assert_eq!(sc03.permission_events.as_deref(), Some("NOT_OBSERVED"));
        assert_eq!(sc03.error_code, None);
        assert!(sc03.failure_behavior.contains("不能编造"));

        let updates = obs
            .pointer("/spontaneous_events/session_update")
            .and_then(Value::as_array)
            .unwrap();
        let permissions = obs
            .pointer("/spontaneous_events/session_request_permission")
            .and_then(Value::as_array)
            .unwrap();
        assert!(updates.is_empty());
        assert!(permissions.is_empty());
        assert_eq!(
            obs.pointer("/spontaneous_events/counts/session_request_permission")
                .and_then(Value::as_u64),
            Some(0)
        );

        // Request-level isolation is observed, but the SC-02 verdict is still
        // Unknown; HARNESS_OBSERVED is never a client Gate PASS.
        let sc02 = entry(&matrix, "SC-02");
        assert_eq!(sc02.status, Status::Unknown);
        assert_eq!(sc02.request_level_isolation.as_deref(), Some("OBSERVED"));
        assert_eq!(sc02.session_level_isolation.as_deref(), Some("Unknown"));

        let evidence = build_evidence(&matrix, &matrix_bytes, &obs_bytes);
        let rendered = render_evidence(&evidence);
        assert!(!rendered.contains("\"status\":\"Supported\""));
        assert!(!rendered.contains("\"status\":\"Unsupported\""));
        assert!(!rendered.contains("duplicate_event_pass"));
    }

    #[test]
    fn counts_aggregate_to_3_unknown() {
        let (matrix, _, _, _) = load_real();
        let counts = aggregate_counts(&matrix.entries);
        assert_eq!(matrix.entries.len(), 3);
        assert_eq!(
            counts,
            Counts {
                supported: 0,
                unsupported: 0,
                unknown: 3
            }
        );
        assert_eq!(matrix.counts, counts);
        assert!(validate_matrix(&matrix).is_ok());

        // Negative case 1: an Unknown entry promoted to Supported is rejected
        // even when counts are kept self-consistent.
        let mut promoted = matrix.clone();
        promoted.entries[0].status = Status::Supported;
        promoted.counts.supported += 1;
        promoted.counts.unknown -= 1;
        let err = validate_matrix(&promoted).unwrap_err();
        assert!(
            err.0.contains("stay Unknown") || err.0.contains("counts must aggregate"),
            "validator must reject promotion: {err}"
        );

        // Negative case 2: counts claiming a Supported entry are rejected by
        // the aggregation check.
        let mut bad_counts = matrix;
        bad_counts.counts.supported = 1;
        bad_counts.counts.unknown = 2;
        let err = validate_matrix(&bad_counts).unwrap_err();
        assert!(
            err.0.contains("do not match") || err.0.contains("counts must aggregate"),
            "validator must reject bad counts: {err}"
        );
    }

    #[test]
    fn ids_returned_exact_match() {
        let (_, _, _, obs) = load_real();
        for (path, expected) in [
            ("/scenarios/scenario_a", vec![10, 11, 12]),
            ("/scenarios/scenario_b", vec![20, 21, 22, 23]),
            ("/scenarios/scenario_c", vec![30, 31, 32]),
            ("/scenarios/scenario_d/round2", vec![60, 61, 62]),
            ("/scenarios/scenario_d/round3", vec![70, 71, 72]),
        ] {
            assert_eq!(id_array(&obs, &format!("{path}/request_ids")).unwrap(), expected);
            assert_eq!(id_array(&obs, &format!("{path}/ids_returned")).unwrap(), expected);
        }
        assert!(validate_observations(&obs).is_ok());
    }

    #[test]
    fn evidence_is_deterministic_and_complete() {
        let (matrix, matrix_bytes, obs_bytes, _) = load_real();
        let evidence = build_evidence(&matrix, &matrix_bytes, &obs_bytes);
        assert_eq!(
            evidence["negotiated_protocol_version"].as_u64(),
            Some(NEGOTIATED_PROTOCOL_VERSION)
        );
        assert_eq!(evidence["counts"]["supported"].as_u64(), Some(0));
        assert_eq!(evidence["counts"]["unsupported"].as_u64(), Some(0));
        assert_eq!(evidence["counts"]["unknown"].as_u64(), Some(3));
        assert_eq!(evidence["entries"].as_array().unwrap().len(), 3);
        assert_eq!(
            evidence["isolation_matrix_sha256"].as_str(),
            Some(sha256_hex(&matrix_bytes).as_str())
        );
        assert_eq!(
            evidence["concurrency_observations_sha256"].as_str(),
            Some(sha256_hex(&obs_bytes).as_str())
        );
        let expected_digest =
            sha256_hex([matrix_bytes.as_slice(), obs_bytes.as_slice()].concat().as_slice());
        assert_eq!(evidence["evidence_digest"].as_str(), Some(expected_digest.as_str()));

        let again = build_evidence(&matrix, &matrix_bytes, &obs_bytes);
        let rendered = render_evidence(&evidence);
        assert_eq!(rendered, render_evidence(&again));
        assert!(!rendered.contains("timestamp"));
        assert!(!rendered.contains("tested_at"));
    }

    #[test]
    fn load_fixtures_rejects_broken_input() {
        let tmp = std::env::temp_dir().join(format!(
            "acp-concurrency-probe-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("isolation-matrix.json"), b"{ not json").unwrap();
        fs::write(tmp.join("concurrency-observations.json"), b"{}").unwrap();
        let err = load_fixtures(&tmp).unwrap_err();
        assert!(err.contains("failed to parse isolation-matrix.json"), "{err}");
        fs::remove_dir_all(&tmp).unwrap();

        let err = load_fixtures(Path::new("/nonexistent/acp-concurrency-probe-fixtures")).unwrap_err();
        assert!(err.contains("failed to read"), "{err}");
    }
}
