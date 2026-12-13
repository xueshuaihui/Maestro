//! CLI Scanner (TASK-I1.1-007, ARC-002 §2/§4).
//!
//! Bounded, shell-free candidate collection and probing:
//!
//! * [`path`] — executables in `PATH` directories (shallow, no recursion,
//!   capacity-capped; Windows resolves against `PATHEXT`);
//! * [`known_dirs`] — the platform-known installation directories, compiled
//!   per `cfg` into the *same* binary;
//! * [`saved`] — caller-supplied saved / manual paths;
//! * [`probe`] — `std::process::Command` with an argument array (never a
//!   shell line), a fixed timeout budget, and strict per-candidate isolation:
//!   a timeout kills only that child process, a spawn failure marks only that
//!   candidate.
//!
//! The async API ([`Scanner::probe_all`]) runs on a background thread and
//! pushes one [`maestro_ports::ScannerProgress`] per candidate through a
//! `std::sync::mpsc` channel, so the caller is never blocked (AC-03).

pub mod known_dirs;
pub mod path;
pub mod probe;
pub mod saved;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use maestro_ports::{CandidateOrigin, ProbeRequest, ProbeResult, ScanCandidate, ScannerProgress};

/// Hard capacity caps. Every collection is shallow and bounded (ARC-002 §2:
/// no whole-disk recursion).
pub const MAX_CANDIDATES_PER_DIR: usize = 256;
pub const MAX_TOTAL_CANDIDATES: usize = 1024;

/// The Scanner facade. Stateless: every entry point is a pure function of its
/// arguments plus the host file system.
pub struct Scanner;

/// The collection core behind [`Scanner::collect`], split out so tests can pin
/// the sources deterministically (the live `PATH` cannot be frozen in parallel
/// test binaries).
///
/// The automatically scanned sources (`path_dirs`, `known_dirs`) are together
/// bounded by [`MAX_TOTAL_CANDIDATES`] in first-seen order. Valid saved paths
/// are explicit caller data appended after the scan: when the scanned total
/// has reached the cap, saved paths still join (deduped), because a saturated
/// background sweep must never suppress an explicitly saved CLI candidate.
fn collect_from_sources(
    path_dirs: &[PathBuf],
    known_dirs: &[PathBuf],
    saved_paths: &[String],
) -> Vec<ScanCandidate> {
    let mut candidates: Vec<ScanCandidate> = Vec::new();
    let push_scanned = |candidate: ScanCandidate, out: &mut Vec<ScanCandidate>| {
        if out.len() >= MAX_TOTAL_CANDIDATES {
            return;
        }
        if out.iter().any(|known| known.path == candidate.path) {
            return;
        }
        out.push(candidate);
    };
    // Explicit caller data: bounded by the caller's own list length, not by
    // MAX_TOTAL_CANDIDATES. A saturated background sweep must never suppress
    // a saved CLI (SEC MINOR-2 accepted by design).
    let push_saved = |candidate: ScanCandidate, out: &mut Vec<ScanCandidate>| {
        if out.iter().any(|known| known.path == candidate.path) {
            return;
        }
        out.push(candidate);
    };
    for dir in path_dirs {
        for candidate in path::collect_from_dir(dir, MAX_CANDIDATES_PER_DIR) {
            push_scanned(
                ScanCandidate::new(candidate, CandidateOrigin::PathDir),
                &mut candidates,
            );
        }
    }
    for dir in known_dirs {
        for candidate in path::collect_from_dir(dir, MAX_CANDIDATES_PER_DIR) {
            push_scanned(
                ScanCandidate::new(candidate, CandidateOrigin::KnownDir),
                &mut candidates,
            );
        }
    }
    for candidate in saved::collect(saved_paths) {
        push_saved(candidate, &mut candidates);
    }
    candidates
}

impl Scanner {
    /// Collect candidates from `PATH` directories, the platform-known
    /// directories and the caller's saved paths, deduplicated by path in
    /// first-seen order. Automated scan sources are together capped by
    /// [`MAX_TOTAL_CANDIDATES`]; valid saved paths always join regardless.
    pub fn collect(saved_paths: &[String]) -> Vec<ScanCandidate> {
        collect_from_sources(
            &path::path_dirs_from_env(),
            &known_dirs::known_dirs(),
            saved_paths,
        )
    }

    /// One synchronous probe. Bounded: on timeout the child is killed and the
    /// result is [`maestro_ports::ProbeOutcome::TimedOut`]; a spawn failure is
    /// [`maestro_ports::ProbeOutcome::Failed`]. Either way only this request
    /// is affected.
    pub fn probe(request: &ProbeRequest) -> ProbeResult {
        probe::probe(request)
    }

    /// Probe `requests` on a background thread, one
    /// [`maestro_ports::ScannerProgress`] per candidate in order, exactly once
    /// each. The handle is returned immediately: the caller is never blocked
    /// and a slow candidate never blocks the others' progress events.
    pub fn probe_all(requests: Vec<ProbeRequest>) -> ScanHandle {
        let total = requests.len();
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            for request in requests {
                let result = probe::probe(&request);
                let progress = ScannerProgress {
                    candidate_path: request.executable.clone(),
                    result,
                };
                // The receiver is owned by the handle; a dropped handle only
                // means nobody is listening any more, so the send failing is
                // fine and must not panic in the worker.
                let _ = sender.send(progress);
            }
        });
        ScanHandle { total, receiver }
    }
}

/// Handle over an in-flight [`Scanner::probe_all`] run.
pub struct ScanHandle {
    total: usize,
    receiver: Receiver<ScannerProgress>,
}

impl ScanHandle {
    /// How many progress events this run will deliver in total.
    pub fn total(&self) -> usize {
        self.total
    }

    /// The progress channel. One event per candidate, in request order.
    pub fn receiver(&self) -> &Receiver<ScannerProgress> {
        &self.receiver
    }

    /// Drain every remaining progress event. Returns them in order; blocks
    /// until the background thread finishes (only the caller of *this*
    /// method waits, nobody else is ever blocked).
    pub fn collect(self) -> Vec<ScannerProgress> {
        self.receiver.into_iter().collect()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    use maestro_ports::{ProbeOutcome, DEFAULT_PROBE_TIMEOUT, MAX_PROBE_TIMEOUT};

    #[test]
    fn probe_all_returns_immediately_and_delivers_complete_progress() {
        // A hung candidate first, so a blocking implementation would deadlock
        // the *caller* even though every candidate is still bounded.
        let requests = vec![
            ProbeRequest::new(fixture::hanging_script(), Vec::new())
                .with_timeout(Duration::from_millis(150)),
            ProbeRequest::new(fixture::ok_script(), Vec::new()),
            ProbeRequest::new("/definitely/missing/binary", Vec::new()),
        ];
        let started = Instant::now();
        let handle = Scanner::probe_all(requests);
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "probe_all must return without waiting for the probes"
        );
        assert_eq!(handle.total(), 3);
        let progress = handle.collect();
        assert_eq!(
            progress.len(),
            3,
            "progress is complete: one event per candidate"
        );
        assert_eq!(progress[0].result.outcome, ProbeOutcome::TimedOut);
        assert_eq!(progress[1].result.outcome, ProbeOutcome::Exited);
        assert_eq!(progress[1].result.exit_code, Some(0));
        assert_eq!(progress[2].result.outcome, ProbeOutcome::Failed);
        assert_eq!(progress[0].candidate_path, fixture::hanging_script());
    }

    #[test]
    fn single_probe_defaults_to_the_fixed_budget() {
        let request = ProbeRequest::new(fixture::ok_script(), Vec::new());
        assert_eq!(request.timeout(), DEFAULT_PROBE_TIMEOUT);
        assert!(MAX_PROBE_TIMEOUT >= DEFAULT_PROBE_TIMEOUT);
    }
    /// Saturated-scan tests: fixture dirs with synthetic content.
    fn saturation_fixture_base(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("maestro-scanner-saturation-{}", name));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("create saturation fixture dir");
        base
    }

    /// Create `n` empty executable files in `dir` (0o755) and return their
    /// paths in creation order.
    fn write_execs(dir: &PathBuf, n: usize) -> Vec<String> {
        fs::create_dir_all(dir).expect("create scanned dir");
        let mut paths = Vec::new();
        for index in 0..n {
            let path = dir.join(format!("exec-{index:04}"));
            fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write exec fixture");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
                .expect("chmod exec fixture");
            paths.push(path.to_string_lossy().into_owned());
        }
        paths
    }

    #[test]
    fn saved_paths_join_when_the_scanned_total_is_saturated() {
        // Saturate the automated sweep (dirs × 256 > MAX_TOTAL_CANDIDATES)
        // and confirm an explicit saved path still joins as its own origin.
        let base = saturation_fixture_base("saturated");
        let mut path_dirs: Vec<PathBuf> = Vec::new();
        for index in 0..5 {
            let dir = base.join(format!("scanned-{index}"));
            write_execs(&dir, MAX_CANDIDATES_PER_DIR);
            path_dirs.push(dir);
        }
        let saved = write_execs(&base.join("saved-home"), 1).remove(0);

        let saved_inputs = [saved.clone()];
        let candidates = collect_from_sources(&path_dirs, &[], &saved_inputs);
        let scanned_count = candidates
            .iter()
            .filter(|c| c.origin == CandidateOrigin::PathDir)
            .count();
        assert_eq!(
            scanned_count, MAX_TOTAL_CANDIDATES,
            "the total cap binds the automated sweep mid-way"
        );
        let saved_entries: Vec<ScanCandidate> = candidates
            .iter()
            .filter(|c| c.origin == CandidateOrigin::SavedPath)
            .cloned()
            .collect();
        assert_eq!(
            saved_entries.len(),
            1,
            "a valid saved path joins even after the cap is reached"
        );
        assert_eq!(saved_entries[0].path, saved);
        assert_eq!(candidates.len(), MAX_TOTAL_CANDIDATES + 1);
    }

    #[test]
    fn a_saved_path_that_matches_a_scanned_candidate_is_deduplicated() {
        let base = saturation_fixture_base("dedupe");
        let scanned = base.join("scanned");
        write_execs(&scanned, 1);
        let scanned_path = scanned.join("exec-0000").to_string_lossy().into_owned();

        let candidates = collect_from_sources(&[scanned], &[], &[scanned_path]);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].origin, CandidateOrigin::PathDir);
    }

    /// Script fixtures shared by the scanner tests. Cheap to create once per
    /// test binary run.
    pub(super) mod fixture {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        use std::path::PathBuf;
        use std::sync::OnceLock;

        fn base() -> &'static PathBuf {
            static BASE: OnceLock<PathBuf> = OnceLock::new();
            BASE.get_or_init(|| {
                let dir = std::env::temp_dir()
                    .join(format!("maestro-scanner-fixtures-{}", std::process::id()));
                let _ = fs::remove_dir_all(&dir);
                fs::create_dir_all(&dir).expect("create fixture dir");
                write_script(&dir, "ok", "#!/bin/sh\nexit 0\n");
                write_script(&dir, "failing", "#!/bin/sh\nexit 2\n");
                write_script(&dir, "hanging", "#!/bin/sh\nsleep 30\n");
                // A spaced + quoted directory exercises the no-shell rule.
                let spaced = dir.join("maestro 007 'quoted'");
                fs::create_dir_all(&spaced).expect("create spaced fixture dir");
                write_script(
                    &spaced,
                    "echo-arg",
                    "#!/bin/sh\nprintf '%s' \"$1\" > arg.out\n",
                );
                dir
            })
        }

        fn write_script(dir: &std::path::Path, name: &str, body: &str) {
            let path = dir.join(name);
            fs::write(&path, body).expect("write fixture script");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
                .expect("make fixture script executable");
        }

        pub fn ok_script() -> String {
            base().join("ok").to_string_lossy().into_owned()
        }

        pub fn hanging_script() -> String {
            base().join("hanging").to_string_lossy().into_owned()
        }
    }
}
