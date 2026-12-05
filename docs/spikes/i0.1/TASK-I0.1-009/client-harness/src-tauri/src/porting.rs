//! Real, on-disk provenance and platform self-test commands (WP-004).
//!
//! Every value is measured at call time: git commands actually run, files are
//! actually read and the probes in `platform::self_test` actually execute.
//! Nothing here invents a macOS result — an empty regression directory yields
//! `UNSUPPORTED` with the machine-A dispatcher path.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

pub const BASELINE_COMMIT: &str = "e48b655d0e1896ac1a230d44e3c332c6b0d24a1d";
pub const SOURCE_DIR: &str = "docs/spikes/i0.1/TASK-I0.1-001/";
pub const ATTESTATION_REL: &str =
    "docs/spikes/i0.1/TASK-I0.1-009/evidence/zero-diff-attestation.txt";

#[derive(Debug, Clone, Serialize)]
pub struct Provenance {
    pub baseline: String,
    pub diff_exit_code: i32,
    pub diff_stdout: String,
    pub diff_file_count: usize,
    pub source_tree_sha: String,
    pub attestation_path: String,
    pub attestation_found: bool,
    pub macos_regression: MacosRegressionStatus,
}

#[derive(Debug, Clone, Serialize)]
pub struct MacosRegressionStatus {
    pub status: String,
    pub run_id: String,
    pub tested_commit_sha: String,
    pub reason: String,
    pub dispatcher: String,
}

fn repo_root() -> PathBuf {
    // <src-tauri>/../../../../../.. == repository root; canonicalise when we can.
    let candidate = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../..");
    candidate.canonicalize().unwrap_or(candidate)
}

fn git(root: &Path, args: &[&str]) -> (i32, String, String) {
    match Command::new("git").args(args).current_dir(root).output() {
        Ok(output) => (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).trim().to_string(),
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ),
        Err(err) => (-1, String::new(), err.to_string()),
    }
}

pub fn compute_porting_provenance() -> Provenance {
    let root = repo_root();
    let (diff_exit, diff_out, diff_err) = git(
        &root,
        &[
            "diff",
            "--name-only",
            BASELINE_COMMIT,
            "--",
            SOURCE_DIR,
        ],
    );
    let diff_stdout = if diff_out.is_empty() { diff_err } else { diff_out };
    let diff_file_count = if diff_stdout.is_empty() {
        0
    } else {
        diff_stdout.lines().count()
    };
    let (_, tree_sha, _) = git(
        &root,
        &[
            "rev-parse",
            &format!("{BASELINE_COMMIT}:{SOURCE_DIR}"),
        ],
    );
    let attestation = root.join(ATTESTATION_REL);
    Provenance {
        baseline: BASELINE_COMMIT.to_string(),
        diff_exit_code: diff_exit,
        diff_stdout: if diff_stdout.is_empty() {
            "<empty — zero diff>".to_string()
        } else {
            diff_stdout
        },
        diff_file_count,
        source_tree_sha: if tree_sha.is_empty() {
            "TREE_SHA_NOT_FOUND".to_string()
        } else {
            tree_sha
        },
        attestation_path: ATTESTATION_REL.to_string(),
        attestation_found: attestation.is_file(),
        macos_regression: compute_macos_regression_status(),
    }
}

pub fn compute_macos_regression_status() -> MacosRegressionStatus {
    let root = repo_root();
    let dir = root.join("docs/spikes/i0.1/TASK-I0.1-009/evidence/macos-regression");
    let dispatcher = "machine A Orchestrator → dispatch Client Operation Verifier on this PR head SHA → archive evidence/macos-regression/<run-id>/index.json".to_string();
    let mut runs: Vec<PathBuf> = fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    runs.sort();
    for run in runs {
        let index = run.join("index.json");
        let Ok(text) = fs::read_to_string(&index) else { continue };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let status = value
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("NOT_TESTED")
            .to_string();
        let tested = value
            .get("tested_commit_sha")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        return MacosRegressionStatus {
            status,
            run_id: run
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            tested_commit_sha: tested,
            reason: "read from the archived index.json; machine B never infers a macOS result"
                .to_string(),
            dispatcher,
        };
    }
    MacosRegressionStatus {
        status: "UNSUPPORTED".to_string(),
        run_id: String::new(),
        tested_commit_sha: String::new(),
        reason: "machine A has not dispatched an independent Client Operation Verifier on this PR head SHA; maintainer approval required (card AC-03)".to_string(),
        dispatcher,
    }
}

#[tauri::command]
pub fn platform_self_test() -> crate::platform::PlatformSelfTest {
    crate::platform::self_test()
}

// The IPC names below are the exact strings `src/lib/tauriHost.ts` invokes.
// They must never gain a suffix: a `_command` suffix on either side is a
// silent "Command ... not found" in the UI, not a compile error.
#[tauri::command]
pub fn porting_provenance() -> Provenance {
    compute_porting_provenance()
}

#[tauri::command]
pub fn macos_regression_status() -> MacosRegressionStatus {
    compute_macos_regression_status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_and_source_are_pinned() {
        // Authoritative 009 baseline: the pre-harness main HEAD after the
        // D-14 cross-platform task state was merged (PR #16). The scenario
        // manifest and VERIFY.md must quote this exact value.
        assert_eq!(
            BASELINE_COMMIT,
            "e48b655d0e1896ac1a230d44e3c332c6b0d24a1d"
        );
        assert_eq!(BASELINE_COMMIT.len(), 40);
        assert!(SOURCE_DIR.contains("TASK-I0.1-001"));
        assert!(ATTESTATION_REL.contains("TASK-I0.1-009"));
    }

    #[test]
    fn missing_macos_evidence_is_unsupported_not_pass() {
        let root = repo_root();
        let dir = root.join("docs/spikes/i0.1/TASK-I0.1-009/evidence/macos-regression");
        if fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .all(|entry| !entry.path().is_dir())
        {
            let status = compute_macos_regression_status();
            assert_eq!(status.status, "UNSUPPORTED");
            assert!(status.dispatcher.contains("machine A"));
        }
    }

    #[test]
    fn provenance_reports_a_real_git_baseline() {
        let p = compute_porting_provenance();
        assert_eq!(p.baseline, BASELINE_COMMIT);
        assert!(p.diff_exit_code == 0);
        assert_eq!(p.diff_file_count, 0, "001 diff must be empty: {}", p.diff_stdout);
        assert!(p.source_tree_sha.len() >= 7);
    }

    fn read_normalised(rel: &str) -> String {
        let path = repo_root().join("docs/spikes/i0.1/TASK-I0.1-009/client-harness").join(rel);
        fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
            .replace("\r\n", "\n")
    }

    /// The IPC name is a string contract across two languages: a rename on one
    /// side alone compiles fine and then fails at runtime with
    /// "Command ... not found" (this is exactly how AC-03 broke at fd13cc9).
    #[test]
    fn ipc_command_names_match_the_frontend_and_have_no_suffix() {
        let rust = read_normalised("src-tauri/src/porting.rs");
        let handler = read_normalised("src-tauri/src/shell.rs");
        let frontend = read_normalised("src/lib/tauriHost.ts");

        for name in ["porting_provenance", "macos_regression_status"] {
            assert!(
                rust.contains(&format!("#[tauri::command]\npub fn {name}(")),
                "porting.rs must declare #[tauri::command] pub fn {name}"
            );
            assert!(
                handler.contains(&format!("crate::porting::{name}")),
                "shell.rs generate_handler! must register crate::porting::{name}"
            );
            assert!(
                frontend.contains(&format!("\"{name}\"")),
                "tauriHost.ts must invoke \"{name}\""
            );
            assert!(!rust.contains(&format!("{name}_command")), "{name}_command leaked");
            assert!(!handler.contains(&format!("{name}_command")), "{name}_command leaked");
        }
        assert!(
            !frontend.contains("_command\""),
            "no invoke() name may carry a _command suffix"
        );
    }
}
