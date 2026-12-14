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
}
