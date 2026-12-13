//! Ports (hexagonal boundaries). No implementations live here.
//!
//! Dependency-free by design (D-K7): a port that needs a crate is not a port,
//! it is an adapter decision leaking inward.

use std::time::Duration;

/// Wall clock boundary. Tests substitute a fixed clock instead of sleeping.
pub trait Clock {
    fn now_unix_ms(&self) -> i64;
}

/// Identity boundary. Idempotency keys and Run ids must be minted behind this
/// trait so tests can produce deterministic values.
pub trait IdGenerator {
    fn next_id(&self) -> String;
}

// --- CLI Scanner port types (TASK-I1.1-007, ARC-002 §2/§4). Type-only: the
// probing implementation lives in `maestro-adapters`, the orchestration in
// `maestro-daemon`. Everything here is std-only so both layers can depend on
// it without dragging a third-party crate inward (D-K7).

/// Where a scanned candidate came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateOrigin {
    /// A directory listed in the `PATH` (Windows: resolved against `PATHEXT`).
    PathDir,
    /// A platform-known installation directory (`/usr/local/bin`,
    /// `/opt/homebrew/bin`, …).
    KnownDir,
    /// A caller-supplied saved / manually registered path.
    SavedPath,
}

/// One executable candidate found by a scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanCandidate {
    pub path: String,
    pub origin: CandidateOrigin,
}

impl ScanCandidate {
    pub fn new(path: impl Into<String>, origin: CandidateOrigin) -> Self {
        Self {
            path: path.into(),
            origin,
        }
    }
}

/// A caller-supplied saved path. Kept as a distinct type so a saved path can
/// never be confused with a scanned one at a call site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPath(pub String);

/// The fixed probe budget. ARC-002 §4: probes run a `--version`-style
/// invocation with a *fixed* timeout — configurable, but hard-capped so a
/// hung binary can never extend the budget.
pub const DEFAULT_PROBE_TIMEOUT: Duration = Duration::from_secs(5);
pub const MAX_PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Bound on the captured output summary; probe output is never persisted or
/// logged in full, and never lands in an echoable schema field.
pub const OUTPUT_SUMMARY_LIMIT: usize = 512;

/// A probe invocation: one executable plus an **argument array** and a fixed
/// timeout budget. There is deliberately no `shell line` field: the probe can
/// only ever be `Command::new(executable).args(args)` — word splitting and
/// shell metacharacters are unreachable by construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRequest {
    pub executable: String,
    pub args: Vec<String>,
    timeout: Duration,
}

impl ProbeRequest {
    /// `--version`-style request with the default budget.
    pub fn new(executable: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            executable: executable.into(),
            args,
            timeout: DEFAULT_PROBE_TIMEOUT,
        }
    }

    /// Override the budget; clamped to [`MAX_PROBE_TIMEOUT`].
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout.min(MAX_PROBE_TIMEOUT);
        self
    }

    /// The (clamped) budget this probe may use.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
}

/// How a probe ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// The process ran and exited on its own.
    Exited,
    /// The process exceeded its budget and was killed.
    TimedOut,
    /// The probe itself failed (spawn error, IO error): only this candidate
    /// is affected.
    Failed,
}

/// The result of one probe. `output_summary` is truncated to
/// [`OUTPUT_SUMMARY_LIMIT`] characters and is diagnostics-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeResult {
    pub outcome: ProbeOutcome,
    pub exit_code: Option<i32>,
    pub output_summary: Option<String>,
}

/// Per-candidate progress: one event per probed candidate, in order, exactly
/// once each — so progress completeness is observable by counting events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannerProgress {
    pub candidate_path: String,
    pub result: ProbeResult,
}

// --- CLI Registry persistence port (TASK-I1.1-008). std-only, D-K7.
//
// The adapter that implements [`CliRegistryRepository`] owns rusqlite; this
// boundary only names the records and the operations. Nothing here references
// employees or sessions: the write surface is the four discovery tables plus
// the event table, exactly as declared in `contracts/schema.sql:10-85`.

/// Stable code + human-readable cause for a registry persistence failure.
/// The code is the wire surface; the message is diagnostics-only and carries
/// no secrets or private reasoning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryError {
    pub code: &'static str,
    pub message: String,
}

impl RegistryError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RegistryError {}

/// Value persisted into `cli_installations.health_state`. A scan never
/// fabricates a healthy result: unprobed candidates keep `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryHealthState {
    Unknown,
    Healthy,
    Degraded,
    Unhealthy,
}

impl RegistryHealthState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Unhealthy => "unhealthy",
        }
    }
}

/// Value persisted into `cli_installations.auth_state`. A discovery scan never
/// authenticates, so every scan leaves `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryAuthState {
    Unknown,
}

impl RegistryAuthState {
    pub fn as_str(self) -> &'static str {
        "unknown"
    }
}

/// Which product table an installation record is written to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallationTarget {
    Cli,
    AgentClient,
}

/// Deterministic id for an installation: `cli-<fp tail>` or `app-<fp tail>`.
/// Same fingerprint always resolves to the same id, so a rescan is an UPDATE
/// rather than a second row (AC-01).
pub fn installation_id_for(target: InstallationTarget, fingerprint: &str) -> String {
    let tail = fingerprint.strip_prefix("fp-").unwrap_or(fingerprint);
    match target {
        InstallationTarget::Cli => format!("cli-{tail}"),
        InstallationTarget::AgentClient => format!("app-{tail}"),
    }
}

/// One row of `cli_scan_runs`. `scan_id` is the primary key and the correlation
/// anchor for every installation, candidate and event row of the scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanRunRecord {
    pub scan_id: String,
    pub mode: String,
    pub state: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub discovered_count: i64,
    pub updated_count: i64,
    pub failed_count: i64,
    pub summary_json: String,
}

impl ScanRunRecord {
    pub fn running(
        scan_id: impl Into<String>,
        mode: impl Into<String>,
        started_at: impl Into<String>,
    ) -> Self {
        Self {
            scan_id: scan_id.into(),
            mode: mode.into(),
            state: "running".to_string(),
            started_at: started_at.into(),
            finished_at: None,
            discovered_count: 0,
            updated_count: 0,
            failed_count: 0,
            summary_json: "{}".to_string(),
        }
    }
}

/// One row destined for `cli_installations` or `agent_client_apps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallationRecord {
    pub installation_id: String,
    pub target: InstallationTarget,
    pub client_kind: String,
    pub display_name: String,
    pub executable_path: String,
    pub bundle_id: Option<String>,
    pub version_raw: Option<String>,
    pub fingerprint: String,
    pub resource_kind: String,
    pub discovery_state: String,
    pub adapter_state: String,
    pub health_state: RegistryHealthState,
    pub auth_state: RegistryAuthState,
    /// Evidence sources; merged with the stored set for agent clients so a
    /// second observation adds evidence without a second row.
    pub sources: Vec<String>,
    pub scan_id: String,
    pub checked_at: String,
}

/// One row of `cli_scan_candidates`. `candidate_id` is deterministic from the
/// scan id and ordinal, so a repeated write is a no-op instead of a duplicate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateRecord {
    pub candidate_id: String,
    pub scan_id: String,
    pub candidate_path: String,
    pub resource_kind: String,
    pub source: String,
    pub detection_state: String,
    pub installation_id: Option<String>,
    pub probed_at: String,
}

impl CandidateRecord {
    pub fn new(scan_id: &str, ordinal: usize, path: impl Into<String>) -> Self {
        Self {
            candidate_id: format!("cand-{scan_id}-{ordinal:04}"),
            scan_id: scan_id.to_string(),
            candidate_path: path.into(),
            resource_kind: "cli_executable".to_string(),
            source: "unknown".to_string(),
            detection_state: "observed".to_string(),
            installation_id: None,
            probed_at: String::new(),
        }
    }
}

/// One event row. The caller supplies `canonical_preimage` so this crate never
/// takes a dependency on the application-side event rules (D-K7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEventRecord {
    pub event_type: String,
    pub aggregate_type: String,
    pub aggregate_id: String,
    pub source: String,
    pub correlation_id: String,
    pub causation_id: Option<String>,
    pub payload_json: String,
    pub occurred_at: String,
    pub recorded_at: String,
    pub canonical_preimage: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventAppendOutcome {
    pub event_id: String,
    pub cursor: i64,
    pub inserted: bool,
}

/// Everything one scan persists, assembled by the caller from the discovery
/// report. `checked_at` is written to every touched row so a scan is traceable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanPersistenceBatch {
    pub scan_id: String,
    pub checked_at: String,
    pub installations: Vec<InstallationRecord>,
    pub candidates: Vec<CandidateRecord>,
    pub duplicate_count: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PersistSummary {
    pub cli_installations: usize,
    pub agent_client_installations: usize,
    pub candidates: usize,
    pub marked_missing: usize,
    pub duplicates: usize,
}

/// The CLI Registry persistence boundary.
///
/// Implementations write only the four discovery tables (`cli_scan_runs`,
/// `cli_installations`, `cli_scan_candidates`, `agent_client_apps`) and the
/// event table. They never read or write employees/sessions (AC-02).
pub trait CliRegistryRepository {
    fn save_scan_run(&self, run: &ScanRunRecord) -> Result<(), RegistryError>;
    fn finish_scan_run(&self, run: &ScanRunRecord) -> Result<(), RegistryError>;
    fn upsert_installations(
        &self,
        batch: &ScanPersistenceBatch,
    ) -> Result<PersistSummary, RegistryError>;
    fn upsert_candidates(&self, batch: &ScanPersistenceBatch) -> Result<usize, RegistryError>;
    /// Flip installations last seen by an older scan to `missing` **without
    /// deleting** their rows. Historical missing rows stay missing.
    fn mark_missing(&self, scan_id: &str, at: &str) -> Result<usize, RegistryError>;
    fn append_event(
        &self,
        event: &RegistryEventRecord,
    ) -> Result<EventAppendOutcome, RegistryError>;
    /// Atomic variant: installations + candidates + mark_missing in one
    /// transaction, so an interrupted scan leaves either all or none of it.
    fn persist_scan(&self, batch: &ScanPersistenceBatch) -> Result<PersistSummary, RegistryError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedClock(i64);
    impl Clock for FixedClock {
        fn now_unix_ms(&self) -> i64 {
            self.0
        }
    }

    struct SeqIds(std::cell::Cell<u32>);
    impl IdGenerator for SeqIds {
        fn next_id(&self) -> String {
            let next = self.0.get() + 1;
            self.0.set(next);
            format!("run-{next:04}")
        }
    }

    #[test]
    fn clock_is_injectable_without_sleeping() {
        let clock = FixedClock(1_700_000_000_000);
        assert_eq!(clock.now_unix_ms(), 1_700_000_000_000);
    }

    #[test]
    fn id_generator_is_deterministic_in_tests() {
        let ids = SeqIds(std::cell::Cell::new(0));
        assert_eq!(ids.next_id(), "run-0001");
        assert_eq!(ids.next_id(), "run-0002");
    }

    #[test]
    fn probe_request_defaults_to_the_fixed_budget() {
        let request = ProbeRequest::new("/usr/local/bin/claude", vec!["--version".to_string()]);
        assert_eq!(request.timeout(), DEFAULT_PROBE_TIMEOUT);
        assert_eq!(request.args, vec!["--version"]);
    }

    #[test]
    fn probe_request_timeout_is_hard_capped() {
        let request = ProbeRequest::new("/x", Vec::new()).with_timeout(Duration::from_secs(3600));
        assert_eq!(request.timeout(), MAX_PROBE_TIMEOUT);
        let tiny = ProbeRequest::new("/x", Vec::new()).with_timeout(Duration::from_millis(50));
        assert_eq!(tiny.timeout(), Duration::from_millis(50));
    }

    #[test]
    fn scan_candidate_keeps_its_origin() {
        let saved =
            ScanCandidate::new("/tmp/maestro 007/spaced/claude", CandidateOrigin::SavedPath);
        assert_eq!(saved.origin, CandidateOrigin::SavedPath);
        assert_eq!(saved.path, "/tmp/maestro 007/spaced/claude");
    }

    // TASK-I1.1-008: registry port types are std-only and deterministic.

    #[test]
    fn installation_id_is_deterministic_per_fingerprint_and_table() {
        let cli = installation_id_for(InstallationTarget::Cli, "fp-0123456789abcdef");
        let app = installation_id_for(InstallationTarget::AgentClient, "fp-0123456789abcdef");
        assert_eq!(cli, "cli-0123456789abcdef");
        assert_eq!(app, "app-0123456789abcdef");
        assert_eq!(
            cli,
            installation_id_for(InstallationTarget::Cli, "fp-0123456789abcdef"),
            "a rescan must resolve to the same id (AC-01 merge target)"
        );
        assert_ne!(cli, app, "the two product tables never share an id");
    }

    #[test]
    fn registry_state_tokens_match_the_declared_schema() {
        assert_eq!(RegistryHealthState::Unknown.as_str(), "unknown");
        assert_eq!(RegistryHealthState::Healthy.as_str(), "healthy");
        assert_eq!(RegistryHealthState::Degraded.as_str(), "degraded");
        assert_eq!(RegistryHealthState::Unhealthy.as_str(), "unhealthy");
        assert_eq!(RegistryAuthState::Unknown.as_str(), "unknown");
    }

    #[test]
    fn a_running_scan_record_carries_its_anchor_and_empty_counters() {
        let run = ScanRunRecord::running("scan-0001", "manual", "2026-01-01T00:00:00Z");
        assert_eq!(run.scan_id, "scan-0001");
        assert_eq!(run.state, "running");
        assert_eq!(run.summary_json, "{}");
        assert_eq!(run.discovered_count, 0);
    }
}
