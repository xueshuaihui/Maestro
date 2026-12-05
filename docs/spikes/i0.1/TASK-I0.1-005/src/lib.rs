//! TASK-I0.1-005 — session lifecycle capability matrix loader and validator.
//!
//! Reads the frozen fixtures (`fixtures/capability-matrix.json`,
//! `fixtures/lifecycle-observations.json`), validates their aggregation counts
//! (Supported=1 / Unsupported=3 / Unknown=7), and produces deterministic
//! evidence for `--print-evidence`. No timestamps, sorted keys, no secrets.

use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

pub const EXPECTED_SUPPORTED: u64 = 1;
pub const EXPECTED_UNSUPPORTED: u64 = 3;
pub const EXPECTED_UNKNOWN: u64 = 7;
pub const EXPECTED_ENTRY_COUNT: u64 = 11;
pub const NEGOTIATED_PROTOCOL_VERSION: u64 = 1;

/// Status values allowed in the capability matrix.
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
    pub status: Status,
    /// JSON-RPC error code as a string ("-32000", "-32601", "NOT_OBSERVED" or "NONE").
    pub error_code: String,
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
pub struct CapabilityMatrix {
    #[allow(dead_code)]
    pub schema: String,
    #[allow(dead_code)]
    pub task_id: String,
    #[allow(dead_code)]
    pub aggregation_rule: String,
    pub counts: Counts,
    pub entries: Vec<MatrixEntry>,
}

/// Validation error for a capability matrix.
#[derive(Debug, PartialEq, Eq)]
pub struct ValidationError(pub String);

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "capability matrix validation failed: {}", self.0)
    }
}

impl std::error::Error for ValidationError {}

/// Validate aggregation counts, entry fields, and honesty invariants
/// (no entry may rely on host-advertised capabilities alone to be Supported).
pub fn validate_matrix(matrix: &CapabilityMatrix) -> Result<(), ValidationError> {
    let entries = &matrix.entries;
    if entries.len() as u64 != EXPECTED_ENTRY_COUNT {
        return Err(ValidationError(format!(
            "expected {EXPECTED_ENTRY_COUNT} entries, found {}",
            entries.len()
        )));
    }

    let counts = aggregate_counts(entries);
    let declared = &matrix.counts;
    if counts != *declared {
        return Err(ValidationError(format!(
            "declared counts {declared:?} do not match aggregated counts {counts:?}"
        )));
    }

    for entry in entries {
        if entry.id.trim().is_empty() {
            return Err(ValidationError("entry with empty id".into()));
        }
        if entry.error_code.trim().is_empty() {
            return Err(ValidationError(format!("entry {} has empty error_code", entry.id)));
        }
        if entry.failure_behavior.trim().is_empty() {
            return Err(ValidationError(format!(
                "entry {} has empty failure_behavior",
                entry.id
            )));
        }
        if entry.evidence_ref.trim().is_empty() {
            return Err(ValidationError(format!(
                "entry {} has empty evidence_ref",
                entry.id
            )));
        }
        if !entry.evidence_ref.starts_with("fixtures/lifecycle-observations.json#") {
            return Err(ValidationError(format!(
                "entry {} evidence_ref must point into lifecycle-observations.json, found {}",
                entry.id, entry.evidence_ref
            )));
        }
    }

    // Honesty invariant: the only Supported entry allowed is the handshake.
    let supported_ids: Vec<&str> = entries
        .iter()
        .filter(|e| e.status == Status::Supported)
        .map(|e| e.id.as_str())
        .collect();
    if supported_ids != ["initialize_and_restart_handshake"] {
        return Err(ValidationError(format!(
            "only initialize_and_restart_handshake may be Supported (host-advertised loadSession is not verified); found {supported_ids:?}"
        )));
    }

    let expected = Counts {
        supported: EXPECTED_SUPPORTED,
        unsupported: EXPECTED_UNSUPPORTED,
        unknown: EXPECTED_UNKNOWN,
    };
    if counts != expected {
        return Err(ValidationError(format!(
            "counts must aggregate to {EXPECTED_SUPPORTED}/{EXPECTED_UNSUPPORTED}/{EXPECTED_UNKNOWN}, found {counts:?}"
        )));
    }

    // TC-034 invariant: cancel must never be recorded as a completion event.
    if let Some(cancel) = entries.iter().find(|e| e.id == "session_cancel") {
        if cancel.status != Status::Unsupported || cancel.error_code != "-32601" {
            return Err(ValidationError(
                "session_cancel must stay Unsupported with -32601 (a cancel request is not a completion event)".into(),
            ));
        }
    } else {
        return Err(ValidationError("missing session_cancel entry".into()));
    }

    // TC-013/TC-027 invariants: auth-blocked paths stay Unknown.
    for (id, code) in [
        ("session_new", "-32000"),
        ("session_load", "-32000"),
        ("restart_continuity", "-32000"),
    ] {
        let entry = entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| ValidationError(format!("missing {id} entry")))?;
        if entry.status != Status::Unknown || entry.error_code != code {
            return Err(ValidationError(format!(
                "{id} must stay Unknown with error_code {code}; auth failure is never a capability success"
            )));
        }
    }

    Ok(())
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

/// Load and parse both fixtures from a directory (normally CARGO_MANIFEST_DIR/fixtures).
pub fn load_fixtures(fixtures_dir: &Path) -> Result<(CapabilityMatrix, Value), String> {
    let matrix_path = fixtures_dir.join("capability-matrix.json");
    let obs_path = fixtures_dir.join("lifecycle-observations.json");

    let matrix_bytes = fs::read(&matrix_path)
        .map_err(|e| format!("failed to read {}: {e}", matrix_path.display()))?;
    let obs_bytes =
        fs::read(&obs_path).map_err(|e| format!("failed to read {}: {e}", obs_path.display()))?;

    let matrix: CapabilityMatrix = serde_json::from_slice(&matrix_bytes)
        .map_err(|e| format!("failed to parse capability-matrix.json: {e}"))?;
    let observations: Value = serde_json::from_slice(&obs_bytes)
        .map_err(|e| format!("failed to parse lifecycle-observations.json: {e}"))?;
    if !observations.is_object() {
        return Err("lifecycle-observations.json must be a JSON object".into());
    }

    validate_matrix(&matrix).map_err(|e| e.to_string())?;
    Ok((matrix, observations))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Build the deterministic evidence object (sorted keys, no timestamps).
/// `matrix_bytes`/`obs_bytes` are the raw fixture file bytes.
pub fn build_evidence(matrix: &CapabilityMatrix, matrix_bytes: &[u8], obs_bytes: &[u8]) -> Value {
    let entries: Vec<Value> = matrix
        .entries
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "status": e.status.as_str(),
                "error_code": e.error_code,
            })
        })
        .collect();

    json!({
        "negotiated_protocol_version": NEGOTIATED_PROTOCOL_VERSION,
        "negotiation_source": "initialize_response (fixtures/lifecycle-observations.json#initialize)",
        "counts": {
            "supported": matrix.counts.supported,
            "unsupported": matrix.counts.unsupported,
            "unknown": matrix.counts.unknown,
        },
        "entries": entries,
        "capability_matrix_sha256": sha256_hex(matrix_bytes),
        "lifecycle_observations_sha256": sha256_hex(obs_bytes),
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

    fn load_real() -> (CapabilityMatrix, Vec<u8>, Vec<u8>) {
        let dir = fixtures_dir();
        let matrix_bytes = fs::read(dir.join("capability-matrix.json")).unwrap();
        let obs_bytes = fs::read(dir.join("lifecycle-observations.json")).unwrap();
        let matrix: CapabilityMatrix = serde_json::from_slice(&matrix_bytes).unwrap();
        (matrix, matrix_bytes, obs_bytes)
    }

    #[test]
    fn counts_aggregate_to_1_3_7() {
        let (matrix, _, _) = load_real();
        assert_eq!(matrix.entries.len(), 11);
        let counts = aggregate_counts(&matrix.entries);
        assert_eq!(
            counts,
            Counts {
                supported: 1,
                unsupported: 3,
                unknown: 7
            }
        );
        assert_eq!(
            matrix.counts,
            Counts {
                supported: 1,
                unsupported: 3,
                unknown: 7
            }
        );
        assert!(validate_matrix(&matrix).is_ok());
    }

    #[test]
    fn tc_013_on_demand_session_stays_unknown() {
        // TC-013: on-demand Session (created/awakened only at Agent Start).
        // The initialize handshake succeeded, but session/new still failed with
        // -32000 Authentication required — initialize success must NOT promote
        // session_new to Supported.
        let (matrix, _, _) = load_real();
        let new_entry = matrix
            .entries
            .iter()
            .find(|e| e.id == "session_new")
            .expect("session_new entry");
        assert_eq!(new_entry.status, Status::Unknown);
        assert_eq!(new_entry.error_code, "-32000");
        // The handshake being Supported does not lift session_new.
        assert_ne!(new_entry.status, Status::Supported);
        assert!(new_entry
            .failure_behavior
            .to_lowercase()
            .contains("auth"));
    }

    #[test]
    fn tc_027_resume_requires_verified_capability() {
        // TC-027: resume only when the capability is declared AND verified;
        // every resume attempt creates a new Attempt. Advertising is not verifying.
        let (matrix, _, obs_bytes) = load_real();
        let resume = matrix
            .entries
            .iter()
            .find(|e| e.id == "session_resume")
            .expect("session_resume entry");
        let load = matrix
            .entries
            .iter()
            .find(|e| e.id == "session_load")
            .expect("session_load entry");
        assert_eq!(resume.status, Status::Unknown);
        assert_eq!(load.status, Status::Unknown);

        // 004 semantics carried over: the host advertises loadSession=true,
        // but that advertisement alone never yields a Supported entry.
        let obs: Value = serde_json::from_slice(&obs_bytes).unwrap();
        assert!(
            obs["initialize"]["result_summary"]["agent_capabilities"]["loadSession"]
                .as_bool()
                .unwrap(),
            "host advertises loadSession=true; the advertisement itself must not be verification"
        );
        assert_eq!(load.status, Status::Unknown);

        // The matrix may contain exactly one Supported entry: the handshake.
        let supported: Vec<&str> = matrix
            .entries
            .iter()
            .filter(|e| e.status == Status::Supported)
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(
            supported,
            vec!["initialize_and_restart_handshake"],
            "no entry other than the initialize/restart handshake may be Supported; advertising loadSession is not verifying it"
        );
        // Tampering also keeps counts consistent so we reach the honesty check.
        let mut tampered = matrix.clone();
        let load_entry = tampered
            .entries
            .iter_mut()
            .find(|e| e.id == "session_load")
            .unwrap();
        load_entry.status = Status::Supported;
        tampered.counts.supported += 1;
        tampered.counts.unknown -= 1;
        let err = validate_matrix(&tampered).unwrap_err();
        assert!(
            err.0.contains("only initialize_and_restart_handshake"),
            "validator must reject advertising-only promotion: {err}"
        );
    }

    #[test]
    fn tc_034_cancel_does_not_complete() {
        // TC-034: a cancel request is not an end — the Host must confirm and
        // then the Lease is released. Here session/cancel is Unsupported
        // (-32601 Method not found), so no cancel-as-completion semantics exist.
        let (matrix, _, _) = load_real();
        let cancel = matrix
            .entries
            .iter()
            .find(|e| e.id == "session_cancel")
            .expect("session_cancel entry");
        assert_eq!(cancel.status, Status::Unsupported);
        assert_eq!(cancel.error_code, "-32601");

        // The session_cancel entry itself must explicitly deny completion semantics.
        assert!(
            cancel.failure_behavior.contains("not a completion event"),
            "session_cancel entry must record that a cancel request is not a completion event (TC-034)"
        );
        // No entry may describe cancel as completing or stopping a session.
        let forbidden = [
            "cancel completes",
            "cancel is a completion",
            "cancel produces a completion",
            "cancel recorded as",
        ];
        for entry in &matrix.entries {
            let behavior = entry.failure_behavior.to_lowercase();
            for phrase in forbidden {
                assert!(
                    !behavior.contains(phrase),
                    "entry {} must not treat cancel as a completion event (TC-034): contains {phrase:?}",
                    entry.id
                );
            }
        }
        // The completion-event entry itself stays Unknown (NOT_OBSERVED).
        let completion = matrix
            .entries
            .iter()
            .find(|e| e.id == "completion_event_session_update")
            .expect("completion entry");
        assert_eq!(completion.status, Status::Unknown);
        assert_eq!(completion.error_code, "NOT_OBSERVED");
    }

    #[test]
    fn negative_case_bad_matrix_rejected() {
        // In-memory negative case: declared counts disagree with entries.
        let (mut matrix, _, _) = load_real();
        matrix.counts = Counts {
            supported: 2,
            unsupported: 3,
            unknown: 6,
        };
        let err = validate_matrix(&matrix).unwrap_err();
        assert!(
            err.0.contains("do not match") || err.0.contains("aggregate"),
            "validator must reject mismatched counts: {err}"
        );

        // Second negative case: an Unknown entry promoted to Supported is rejected.
        let (mut matrix, _, _) = load_real();
        let entry = matrix
            .entries
            .iter_mut()
            .find(|e| e.id == "session_new")
            .unwrap();
        entry.status = Status::Supported;
        matrix.counts.supported += 1;
        matrix.counts.unknown -= 1;
        let err = validate_matrix(&matrix).unwrap_err();
        assert!(err.0.contains("only initialize_and_restart_handshake"));

        // Third negative case: missing evidence_ref is rejected.
        let (mut matrix, _, _) = load_real();
        let entry = matrix.entries.first_mut().unwrap();
        entry.evidence_ref = "  ".into();
        let err = validate_matrix(&matrix).unwrap_err();
        assert!(err.0.contains("evidence_ref"));
    }

    #[test]
    fn evidence_is_deterministic_and_complete() {
        let (matrix, matrix_bytes, obs_bytes) = load_real();
        let evidence = build_evidence(&matrix, &matrix_bytes, &obs_bytes);
        assert_eq!(
            evidence["negotiated_protocol_version"].as_u64().unwrap(),
            1
        );
        assert_eq!(evidence["counts"]["supported"].as_u64().unwrap(), 1);
        assert_eq!(evidence["counts"]["unsupported"].as_u64().unwrap(), 3);
        assert_eq!(evidence["counts"]["unknown"].as_u64().unwrap(), 7);
        assert_eq!(
            evidence["entries"].as_array().unwrap().len(),
            11,
            "every matrix entry appears in the evidence"
        );

        // Determinism: identical inputs produce byte-identical output.
        let again = build_evidence(&matrix, &matrix_bytes, &obs_bytes);
        assert_eq!(render_evidence(&evidence), render_evidence(&again));

        // evidence_digest must equal sha256 of the concatenated fixture bytes.
        let expected_digest = sha256_hex([matrix_bytes.as_slice(), obs_bytes.as_slice()].concat().as_slice());
        assert_eq!(
            evidence["evidence_digest"].as_str().unwrap(),
            expected_digest
        );

        // No timestamps anywhere in the evidence object.
        let rendered = render_evidence(&evidence);
        assert!(
            !rendered.contains("tested_at") && !rendered.contains("timestamp"),
            "evidence output must be timestamp-free for reproducibility"
        );
    }

    #[test]
    fn load_fixtures_rejects_broken_input() {
        // A directory whose capability-matrix.json is unparseable must fail.
        let tmp = std::env::temp_dir().join(format!(
            "acp-lifecycle-probe-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("capability-matrix.json"), b"{ not json").unwrap();
        fs::write(tmp.join("lifecycle-observations.json"), b"{}").unwrap();
        let err = load_fixtures(&tmp).unwrap_err();
        assert!(err.contains("failed to parse capability-matrix.json"), "{err}");
        fs::remove_dir_all(&tmp).unwrap();

        // A missing directory must fail too.
        let err = load_fixtures(Path::new("/nonexistent/acp-lifecycle-probe-fixtures")).unwrap_err();
        assert!(err.contains("failed to read"), "{err}");
    }
}
