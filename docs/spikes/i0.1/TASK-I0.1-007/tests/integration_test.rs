//! Integration tests (TC-017 / TC-030 / TC-036) against the **real git** on
//! this machine. Git tests must actually run — a missing git is an explicit
//! skip (printed), never a fake pass. Host (DSH) behavior is unit-tested in
//! `src/host.rs` with an explicit skip when DSH is unavailable.
//!
//! NDJSON result-construction and guard string logic are pure and always run.

use worktree_spike::gitx::{locate_git, GitPaths};
use worktree_spike::guard::{self, Rejection};
use worktree_spike::util::{temp_base, unique_id};
use worktree_spike::verify::{finish, Asserts, SCENARIOS};
use worktree_spike::worktree::{parallel_two_writers, Repo};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn locate_git_or_skip() -> Option<GitPaths> {
    match locate_git(None) {
        Ok(paths) => Some(paths),
        Err(err) => {
            eprintln!("SKIP git integration test: no git executable on this machine ({err})");
            None
        }
    }
}

fn scratch(label: &str) -> PathBuf {
    let dir = temp_base().join(format!("maestro-i0.1-007-it-{label}-{}", unique_id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

// ── TC-017: parallel workspaces, distinct paths, parallel writes ────────────

#[test]
fn tc017_parallel_worktrees_write_concurrently_on_distinct_paths() {
    let Some(git) = locate_git_or_skip() else { return };
    let repo = Repo::create(git, "it-tc017").expect("repo");
    let ws = repo.workspace().to_path_buf();
    let wt_a = ws.join("wt-a");
    let wt_b = ws.join("wt-b");

    assert!(repo.add_worktree_new_branch(&wt_a, "feat/a").ok());
    assert!(repo.add_worktree_new_branch(&wt_b, "feat/b").ok());

    // Distinct canonical paths (no prefix overlap).
    let ca = wt_a.canonicalize().expect("canon a");
    let cb = wt_b.canonicalize().expect("canon b");
    assert!(guard::paths_are_disjoint(&ca, &cb), "worktree paths overlap");

    // Concurrent write + commit in both worktrees.
    let (a, b) = parallel_two_writers(
        || format!("{}", 1),
        || format!("{}", 2),
    );
    assert_ne!(a, b);
    let (commit_a, commit_b) = parallel_two_writers(
        || repo.write_and_commit(&wt_a, "a.txt", "A\n"),
        || repo.write_and_commit(&wt_b, "b.txt", "B\n"),
    );
    assert!(commit_a.ok(), "wt-a commit failed: {}", commit_a.stderr_excerpt(200));
    assert!(commit_b.ok(), "wt-b commit failed: {}", commit_b.stderr_excerpt(200));

    let entries = repo.worktree_list().expect("list");
    assert!(entries.iter().any(|e| e.branch.as_deref() == Some("refs/heads/feat/a")));
    assert!(entries.iter().any(|e| e.branch.as_deref() == Some("refs/heads/feat/b")));

    assert!(repo.remove_worktree(&wt_a).ok());
    assert!(repo.remove_worktree(&wt_b).ok());
    // Removed path is reusable.
    assert!(repo.add_worktree_new_branch(&wt_a, "feat/c").ok());
    assert!(repo.cleanup());
}

#[test]
fn tc017_dirty_worktree_is_observable_and_blocks_removal() {
    let Some(git) = locate_git_or_skip() else { return };
    let repo = Repo::create(git, "it-tc017-dirty").expect("repo");
    let ws = repo.workspace().to_path_buf();
    let wt_a = ws.join("wt-a");
    assert!(repo.add_worktree_new_branch(&wt_a, "feat/a").ok());

    let head_before = repo.head_sha().expect("head");
    std::fs::write(wt_a.join("a.txt"), "uncommitted\n").expect("write");
    let status = repo.status_porcelain(&wt_a);
    assert!(status.ok() && !status.stdout.trim().is_empty(), "dirty state must be observable");

    let entries = repo.worktree_list().expect("list while dirty");
    assert_eq!(entries.len(), 2, "main repo + wt-a must still be listed");
    assert_eq!(repo.head_sha().as_deref(), Some(head_before.as_str()), "HEAD must not move");

    let refused = repo.remove_worktree(&wt_a);
    assert!(!refused.ok(), "git must refuse removing a dirty worktree");
    assert!(refused.stderr.contains("modified or untracked"));

    assert!(repo.discard_changes(&wt_a).ok());
    assert!(repo.remove_worktree(&wt_a).ok());
    assert!(repo.cleanup());
}

// ── TC-030: one writing task per branch (git layer) + guard-layer removal ───

#[test]
fn tc030_same_branch_second_checkout_is_refused_by_git() {
    let Some(git) = locate_git_or_skip() else { return };
    let repo = Repo::create(git, "it-tc030").expect("repo");
    let ws = repo.workspace().to_path_buf();
    let wt_a = ws.join("wt-a");
    assert!(repo.add_worktree_new_branch(&wt_a, "feat/a").ok());

    // The conflict request passes the guard (in-root, fresh dir) — git itself
    // must refuse the second checkout of the same branch.
    let wt_dup = ws.join("wt-dup");
    assert!(guard::evaluate(&wt_dup, &ws).is_ok(), "fresh in-root path must pass the guard");
    let refused = repo.add_worktree_existing_branch(&wt_dup, "feat/a");
    assert!(!refused.ok(), "second checkout must fail");
    assert_eq!(refused.exit_code, Some(128), "expected git exit 128");
    assert!(refused.stderr.contains("already used by worktree"));

    // `-b` with an already-existing branch name is refused as well.
    let wt_new = ws.join("wt-new");
    let dup_branch = repo.add_worktree_duplicate_branch(&wt_new, "feat/a");
    assert!(!dup_branch.ok());
    assert!(dup_branch.stderr.contains("already exists"));

    assert!(repo.remove_worktree(&wt_a).ok());
    assert!(repo.cleanup());
}

#[test]
fn tc030_out_of_bounds_remove_is_refused_by_guard_before_git() {
    let Some(git) = locate_git_or_skip() else { return };
    let repo = Repo::create(git, "it-tc030-oob").expect("repo");
    let ws = repo.workspace().to_path_buf();
    // A removal request that traverses outside the root never reaches git:
    // the guard rejects it first, so no `git worktree remove` is spawned.
    let oob = ws.join("..").join("victim-wt");
    let err = guard::evaluate(&oob, &ws).expect_err("guard must refuse traversal remove");
    assert_eq!(err.code, "GUARD_TRAVERSAL_REJECTED");
    assert!(repo.cleanup());
}

// ── TC-036: dangerous path rejection matrix (real temp dirs, never UNC) ─────

#[test]
fn tc036_guard_rejects_every_escape_class() {
    let ws = scratch("tc036");

    // UNC: constructed request string, never accessed.
    assert_eq!(rej_code(&guard::evaluate(Path::new(r"\\server\share\wt"), &ws)), "GUARD_UNC_PATH_REJECTED");
    // Traversal.
    assert_eq!(rej_code(&guard::evaluate(&ws.join("..").join("x"), &ws)), "GUARD_TRAVERSAL_REJECTED");
    // Cross-volume (constructed, never accessed).
    let other = if ws.to_string_lossy()[..2].eq_ignore_ascii_case("c:") { "D:" } else { "C:" };
    assert_eq!(
        rej_code(&guard::evaluate(Path::new(format!(r"{other}\maestro-escape").as_str()), &ws)),
        "GUARD_VOLUME_ESCAPE_REJECTED"
    );
    // .git internals.
    assert_eq!(
        rej_code(&guard::evaluate(&ws.join(".git").join("modules").join("wt"), &ws)),
        "GUARD_DOT_GIT_INTERNAL_REJECTED"
    );
    // Outside root (the temp base itself is the workspace's parent).
    assert_eq!(rej_code(&guard::evaluate(&temp_base(), &ws)), "GUARD_OUTSIDE_ROOT_REJECTED");
    // Existing non-empty dir.
    std::fs::create_dir_all(ws.join("blocked")).expect("blocked");
    std::fs::write(ws.join("blocked").join("x.txt"), b"x").expect("occupy");
    assert_eq!(
        rej_code(&guard::evaluate(&ws.join("blocked"), &ws)),
        "GUARD_EXISTING_NON_EMPTY_DIR_REJECTED"
    );
    // Positive control: a fresh in-root path is allowed.
    assert!(guard::evaluate(&ws.join("wt-a"), &ws).is_ok());

    let _ = std::fs::remove_dir_all(&ws);
}

#[test]
fn tc036_reparse_point_escape_is_rejected_when_creatable() {
    let ws = scratch("tc036-link");
    let outside = scratch("tc036-outside");
    let link = ws.join("lnk-out");
    let created = std::os::windows::fs::symlink_dir(&outside, &link).is_ok()
        || worktree_spike::verify::make_junction(&link, &outside);
    if created {
        assert_eq!(rej_code(&guard::evaluate(&link, &ws)), "GUARD_SYMLINK_ESCAPE_REJECTED");
    } else {
        eprintln!("SKIP: symlink/junction creation unavailable on this account");
    }
    let _ = std::fs::remove_dir_all(&ws);
    let _ = std::fs::remove_dir_all(&outside);
}

fn rej_code(result: &Result<PathBuf, Rejection>) -> &'static str {
    match result {
        Err(rej) => rej.code,
        Ok(_) => panic!("guard unexpectedly accepted a dangerous path"),
    }
}

// ── NDJSON conclusion construction (pure logic, no git needed) ──────────────

#[test]
fn ndjson_conclusion_is_one_compact_line_with_assertions() {
    let mut a = Asserts::default();
    a.add("A01", true, json!({"exit_code": 0}));
    a.add("A02", false, json!({"reason": "expected failure shape"}));
    let result = finish("worktree-parallel-paths", a, json!({"git_source": "test"}));
    assert_eq!(result["scenario"], "worktree-parallel-paths");
    assert_eq!(result["ok"], Value::Bool(false));
    assert_eq!(result["assertions"].as_array().map(Vec::len), Some(2));
    assert_eq!(result["git_source"], "test");
    // serde_json compact form is always a single line.
    let line = result.to_string();
    assert!(!line.contains('\n'));
    // All-pass flips `ok` to true.
    let mut b = Asserts::default();
    b.add("B01", true, json!({}));
    let ok_result = finish("dangerous-path-rejection", b, Value::Null);
    assert_eq!(ok_result["ok"], Value::Bool(true));
    let ok_line = ok_result.to_string();
    assert_eq!(ok_line.matches('\n').count(), 0);
}

#[test]
fn scenario_names_are_the_frozen_three() {
    assert_eq!(
        SCENARIOS,
        ["worktree-parallel-paths", "dangerous-path-rejection", "host-enforcement-matrix"]
    );
}

#[test]
fn assertion_with_null_detail_is_valid() {
    let mut a = Asserts::default();
    let passed = a.add("X", false, Value::Null);
    assert!(!passed);
    assert_eq!(a.items[0]["detail"], Value::Null);
}
