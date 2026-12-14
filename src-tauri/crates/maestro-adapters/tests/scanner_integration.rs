//! Integration tests for the CLI Scanner (TASK-I1.1-007, AC-01/AC-02/AC-03).
//!
//! Fixtures are real executable scripts in temp directories: one good
//! candidate, one that exits non-zero, one that hangs past its budget and one
//! that does not exist at all — all probed side by side, because the contract
//! under test is that a single bad candidate never affects the others.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use maestro_adapters::scanner::{Scanner, MAX_CANDIDATES_PER_DIR};
use maestro_ports::{
    CandidateOrigin, ProbeOutcome, ProbeRequest, DEFAULT_PROBE_TIMEOUT, OUTPUT_SUMMARY_LIMIT,
};

fn fixture_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "maestro-scanner-it-{}-{}",
        name,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create integration fixture dir");
    dir
}

fn write_exec(dir: &Path, name: &str, body: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, body).expect("write fixture script");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
        .expect("make fixture script executable");
    path.to_string_lossy().into_owned()
}

#[test]
fn tc_i1_1_007_ac01_a_hanging_candidate_does_not_block_the_others() {
    let dir = fixture_dir("ac01");
    let ok = write_exec(&dir, "ok", "#!/bin/sh\nexit 0\n");
    let bad = write_exec(&dir, "bad", "#!/bin/sh\nexit 2\n");
    let hanging = write_exec(&dir, "hanging", "#!/bin/sh\nsleep 30\n");
    let missing = "/definitely/missing/tool";

    let requests = vec![
        ProbeRequest::new(&hanging, Vec::new()).with_timeout(Duration::from_millis(200)),
        ProbeRequest::new(&ok, Vec::new()),
        ProbeRequest::new(&bad, Vec::new()),
        ProbeRequest::new(missing, Vec::new()),
    ];
    let started = Instant::now();
    let progress = Scanner::probe_all(requests).collect();
    let elapsed = started.elapsed();

    assert_eq!(progress.len(), 4, "every candidate reports exactly once");
    assert_eq!(progress[0].result.outcome, ProbeOutcome::TimedOut);
    assert_eq!(progress[1].result.outcome, ProbeOutcome::Exited);
    assert_eq!(progress[1].result.exit_code, Some(0));
    assert_eq!(progress[2].result.outcome, ProbeOutcome::Exited);
    assert_eq!(progress[2].result.exit_code, Some(2));
    assert_eq!(progress[3].result.outcome, ProbeOutcome::Failed);
    // The batch is bounded by the hung candidate's budget plus overhead —
    // never by `sleep 30`'s own runtime.
    assert!(
        elapsed < Duration::from_secs(5),
        "single-candidate isolation must bound the whole batch, took {elapsed:?}"
    );
}

#[test]
fn tc_i1_1_007_ac02_no_shell_semantics_even_with_spaces_and_quotes() {
    let dir = fixture_dir("maestro 007 'quoted'");
    let script = write_exec(
        &dir,
        "echo-args",
        "#!/bin/sh\nprintf '%s' \"$1\" > \"$2\"\n",
    );
    let out = dir.join("args.out");
    let nasty = "it's a \"quoted\" arg; rm -rf / & $(echo injected) | pipe";

    let result = Scanner::probe(&ProbeRequest::new(
        &script,
        vec![nasty.to_string(), out.to_string_lossy().into_owned()],
    ));
    assert_eq!(result.outcome, ProbeOutcome::Exited);
    assert_eq!(result.exit_code, Some(0));
    let echoed = fs::read_to_string(&out).expect("args.out");
    assert_eq!(echoed, nasty);
}

#[test]
fn tc_i1_1_007_ac03_probe_all_returns_immediately_and_progress_arrives_incrementally() {
    let dir = fixture_dir("ac03");
    // First candidate is slow: a blocking API would freeze the caller for its
    // whole budget before returning anything.
    let slow = write_exec(&dir, "slow", "#!/bin/sh\nsleep 30\n");
    let ok = write_exec(&dir, "ok", "#!/bin/sh\nexit 0\n");
    let requests = vec![
        ProbeRequest::new(&slow, Vec::new()).with_timeout(Duration::from_millis(400)),
        ProbeRequest::new(&ok, Vec::new()),
    ];

    let started = Instant::now();
    let handle = Scanner::probe_all(requests);
    assert!(
        started.elapsed() < Duration::from_millis(100),
        "probe_all must hand back a handle immediately (AC-03)"
    );

    // The caller stays responsive: it polls with `try_recv`, does its own
    // work in between, and never blocks on the background probes.
    let mut events = Vec::new();
    while events.len() < handle.total() {
        if let Ok(progress) = handle.receiver().try_recv() {
            events.push(progress);
            continue;
        }
        // Simulated UI work between polls; the scanner thread runs meanwhile.
        thread::sleep(Duration::from_millis(10));
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "progress must keep arriving"
        );
    }
    assert_eq!(events.len(), 2, "progress is complete");
    assert_eq!(events[0].result.outcome, ProbeOutcome::TimedOut);
    assert_eq!(events[1].result.outcome, ProbeOutcome::Exited);
}

#[test]
fn tc_i1_1_007_path_scan_collects_fixture_directory_candidates() {
    let dir = fixture_dir("path");
    let a = write_exec(&dir, "tool-a", "#!/bin/sh\nexit 0\n");
    write_exec(&dir, "tool-b", "#!/bin/sh\nexit 0\n");
    fs::write(dir.join("notes.txt"), "not an executable").expect("write plain file");

    // Exercise the explicit-`PATH` collection path via a saved-style sweep:
    // `Scanner::collect` reads the live `PATH`, so here we assert on the
    // directory collector that backs it.
    use maestro_adapters::scanner::path;
    let found = path::collect_from_dir(&dir, MAX_CANDIDATES_PER_DIR);
    assert_eq!(found.len(), 2);
    assert!(found.contains(&a));

    // And the whole sweep over the live host environment stays bounded and
    // deduplicated.
    let candidates = Scanner::collect(&[]);
    assert!(
        candidates.len() <= 1024,
        "the total cap holds on the real host"
    );
    let mut paths: Vec<&str> = candidates.iter().map(|c| c.path.as_str()).collect();
    paths.sort_unstable();
    let before = paths.len();
    paths.dedup();
    assert_eq!(paths.len(), before, "candidates are deduplicated");
}

#[test]
fn tc_i1_1_007_saved_paths_are_included_and_invalid_ones_skipped() {
    let dir = fixture_dir("saved");
    let good = write_exec(&dir, "saved-cli", "#!/bin/sh\nexit 0\n");
    let broken = "/definitely/missing/saved-cli";

    let candidates = Scanner::collect(&[good.clone(), broken.to_string()]);
    let saved: Vec<_> = candidates
        .iter()
        .filter(|c| c.origin == CandidateOrigin::SavedPath)
        .collect();
    assert_eq!(
        saved.len(),
        1,
        "exactly one saved candidate must survive; candidates: {candidates:?}"
    );
    assert_eq!(saved[0].path, good);
}

#[test]
fn tc_i1_1_007_timeout_budget_is_enforced_with_default_and_cap() {
    let dir = fixture_dir("budget");
    let slow = write_exec(&dir, "slow", "#!/bin/sh\nsleep 30\n");

    // Default budget is in force even when the caller forgets to set one.
    let request = ProbeRequest::new(&slow, Vec::new());
    assert_eq!(request.timeout(), DEFAULT_PROBE_TIMEOUT);
    assert_eq!(
        request.with_timeout(Duration::from_secs(9999)).timeout(),
        Duration::from_secs(10)
    );

    let started = Instant::now();
    let result = Scanner::probe(
        &ProbeRequest::new(&slow, Vec::new()).with_timeout(Duration::from_millis(150)),
    );
    assert_eq!(result.outcome, ProbeOutcome::TimedOut);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "budget converges"
    );
}

#[test]
fn tc_i1_1_007_output_summary_is_bounded() {
    let dir = fixture_dir("summary");
    let script = write_exec(&dir, "chatty", "#!/bin/sh\nprintf 'x%.0s' $(seq 1 4000)\n");
    let result = Scanner::probe(&ProbeRequest::new(&script, Vec::new()));
    let summary = result.output_summary.expect("summary captured");
    assert!(summary.chars().count() <= OUTPUT_SUMMARY_LIMIT);
}
