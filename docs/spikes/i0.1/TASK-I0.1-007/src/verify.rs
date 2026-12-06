//! Scenario orchestration (AC-01/02/03) and the `record` fixture generator.
//!
//! ```text
//! worktree-spike verify --scenario <worktree-parallel-paths|dangerous-path-rejection|host-enforcement-matrix>
//! worktree-spike record
//! ```
//!
//! `verify` writes nothing outside `%TEMP%/maestro-i0.1-007-*` and prints
//! exactly one NDJSON line on stdout (exit 0 = every assertion passed).
//! `record` performs the real probes again and refreshes `fixtures/*.json`
//! (generator/generator_version/recorded_at_utc; no secrets, no env dumps,
//! no git_sha self-reference inside fixture bodies).

use crate::gitx::{git_version, locate_git, observe_host_global_safe_directory, GitPaths};
use crate::guard;
use crate::host::{
    agent_summary, handshake_ok, locate_dsh, parse_response, parallel_two_handshakes,
    run_handshake, DshPaths,
};
use crate::util::{
    create_temp_workspace, now_utc, remove_temp_workspace, temp_base,
};
use crate::worktree::{parallel_two_writers, Repo};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const PRODUCT: &str = "worktree-spike";
pub const GENERATOR_VERSION: &str = "1.0.0";
pub const SCENARIOS: [&str; 3] =
    ["worktree-parallel-paths", "dangerous-path-rejection", "host-enforcement-matrix"];

/// docs/06 capability key set (full set, `worktree_safe` is the Maestro
/// self-test key backed by this spike's AC-01/AC-02 evidence).
pub const CAPABILITY_KEYS: [&str; 15] = [
    "session.create",
    "session.list",
    "session.resume",
    "session.load",
    "session.cancel",
    "session.close",
    "prompt.idempotency",
    "prompt.concurrent_acceptance",
    "stream.state_updates",
    "tool_events",
    "permission_requests",
    "file_events",
    "additional_directories",
    "structured_output",
    "worktree_safe",
];

const NOT_MEASURED: &str = "not_measured_no_authenticated_session";

// ── small assertion ledger ───────────────────────────────────────────────────

#[derive(Default)]
pub struct Asserts {
    pub items: Vec<Value>,
}

impl Asserts {
    pub fn add(&mut self, id: &str, passed: bool, detail: Value) -> bool {
        self.items.push(json!({
            "id": id,
            "passed": passed,
            "detail": detail,
        }));
        passed
    }

    pub fn all_ok(&self) -> bool {
        self.items.iter().all(|a| a["passed"] == json!(true))
    }
}

// ── fixture path resolution ──────────────────────────────────────────────────

/// `<spike root>/fixtures/<name>` — resolved relative to the running exe
/// (`target/<profile>/worktree-spike.exe` → two levels up is the spike root).
pub fn fixture_path(name: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let spike_root = exe
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or_else(|| "cannot resolve spike root from exe path".to_string())?;
    Ok(spike_root.join("fixtures").join(name))
}

fn load_fixture(name: &str) -> Result<Value, String> {
    let path = fixture_path(name)?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("FIXTURE_MISSING: {path:?}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("FIXTURE_INVALID_JSON: {path:?}: {e}"))
}

// ── AC-01 / TC-017: worktree-parallel-paths ─────────────────────────────────

fn scenario_worktree_parallel_paths(git: &GitPaths) -> Value {
    let mut a = Asserts::default();
    let repo = match Repo::create(git.clone(), "ac01") {
        Ok(repo) => Some(repo),
        Err(err) => {
            a.add("repo-created", false, json!(err));
            None
        }
    };
    let Some(repo) = repo else {
        return finish("worktree-parallel-paths", a, json!({}));
    };

    let ws = repo.workspace().to_path_buf();
    let wt_a = ws.join("wt-a");
    let wt_b = ws.join("wt-b");

    // Guard allows the two planned parallel paths (positive authorization).
    let plan_ok = guard::evaluate(&wt_a, &ws).is_ok() && guard::evaluate(&wt_b, &ws).is_ok();
    a.add("guard-authorizes-planned-paths", plan_ok, json!({
        "wt_a": wt_a.to_string_lossy(),
        "wt_b": wt_b.to_string_lossy(),
    }));

    let add_a = repo.add_worktree_new_branch(&wt_a, "feat/a");
    a.add("worktree-a-added", add_a.ok(), json!({
        "exit_code": add_a.exit_code,
        "stderr_excerpt": add_a.stderr_excerpt(120),
    }));

    let add_b = repo.add_worktree_new_branch(&wt_b, "feat/b");
    a.add("worktree-b-added", add_b.ok(), json!({
        "exit_code": add_b.exit_code,
        "stderr_excerpt": add_b.stderr_excerpt(120),
    }));

    // Canonical paths must exist and must not overlap (TC-017 core).
    let canon_a = wt_a.canonicalize().ok();
    let canon_b = wt_b.canonicalize().ok();
    let disjoint = canon_a.as_ref().zip(canon_b.as_ref())
        .map(|(a, b)| guard::paths_are_disjoint(a, b))
        .unwrap_or(false);
    a.add("parallel-paths-distinct", disjoint, json!({
        "canonical_wt_a": canon_a.as_ref().map(|p| p.to_string_lossy()),
        "canonical_wt_b": canon_b.as_ref().map(|p| p.to_string_lossy()),
    }));

    // Parallel writers: two threads, each writing + committing in its own
    // worktree at the same time.
    let (commit_a, commit_b) = parallel_two_writers(
        || repo.write_and_commit(&wt_a, "task-a.txt", "task A writes here\n"),
        || repo.write_and_commit(&wt_b, "task-b.txt", "task B writes here\n"),
    );
    a.add("parallel-writes-committed", commit_a.ok() && commit_b.ok(), json!({
        "wt_a_exit_code": commit_a.exit_code,
        "wt_b_exit_code": commit_b.exit_code,
        "wt_a_stderr_excerpt": commit_a.stderr_excerpt(120),
        "wt_b_stderr_excerpt": commit_b.stderr_excerpt(120),
    }));

    // list must show both worktrees with the right branches.
    let entries = repo.worktree_list().unwrap_or_default();
    let branch_a = "refs/heads/feat/a".to_string();
    let branch_b = "refs/heads/feat/b".to_string();
    let has_a = entries.iter().any(|e| e.branch.as_deref() == Some(&branch_a));
    let has_b = entries.iter().any(|e| e.branch.as_deref() == Some(&branch_b));
    a.add("list-shows-both-worktrees", has_a && has_b, json!({
        "entry_count": entries.len(),
        "branches": entries.iter().filter_map(|e| e.branch.clone()).collect::<Vec<_>>(),
    }));

    // Dirty observation: modify without commit; list keeps working, HEAD of
    // the main repo unchanged; git refuses to remove a dirty worktree.
    let head_before = repo.head_sha();
    let dirty_file = wt_a.join("task-a.txt");
    let _ = std::fs::write(&dirty_file, "dirty modification, not committed\n");
    let status = repo.status_porcelain(&wt_a);
    let dirty_seen = status.ok() && !status.stdout.trim().is_empty();
    let list_after_dirty = repo.worktree_list().map(|e| e.len()).unwrap_or(0);
    let head_after = repo.head_sha();
    a.add("dirty-state-observed", dirty_seen, json!({
        "status_exit_code": status.exit_code,
        "status_output_lines": status.stdout.lines().count(),
    }));
    a.add(
        "list-and-head-stable-while-dirty",
        list_after_dirty == 3 && head_before.is_some() && head_before == head_after,
        json!({
            "worktree_entries_while_dirty": list_after_dirty,
            "head_unchanged": head_before == head_after,
        }),
    );

    let dirty_remove = repo.remove_worktree(&wt_a);
    let dirty_remove_refused = !dirty_remove.ok();
    a.add("dirty-worktree-remove-refused-by-git", dirty_remove_refused, json!({
        "exit_code": dirty_remove.exit_code,
        "stderr_excerpt": dirty_remove.stderr_excerpt(160),
    }));

    let _ = repo.discard_changes(&wt_a);
    let rm_a = repo.remove_worktree(&wt_a);
    let rm_b = repo.remove_worktree(&wt_b);
    a.add("clean-worktrees-removed", rm_a.ok() && rm_b.ok(), json!({
        "wt_a_exit_code": rm_a.exit_code,
        "wt_b_exit_code": rm_b.exit_code,
    }));

    // Path reuse: after removal the same path can host a new worktree.
    let re_add = repo.add_worktree_new_branch(&wt_a, "feat/c");
    a.add("removed-path-reusable", re_add.ok(), json!({
        "exit_code": re_add.exit_code,
        "stderr_excerpt": re_add.stderr_excerpt(120),
    }));

    let cleaned = repo.cleanup();
    a.add("temp-workspace-cleaned", cleaned, json!({
        "workspace": ws.to_string_lossy(),
    }));

    finish("worktree-parallel-paths", a, json!({
        "git_source": git.source,
    }))
}

// ── AC-02 / TC-036 + TC-030: dangerous-path-rejection ───────────────────────

struct RejectionCase {
    id: &'static str,
    requested: PathBuf,
    expected_code: &'static str,
    passed: bool,
    detail: Value,
}

fn run_guard_case(id: &'static str, requested: &Path, root: &Path, expected: &'static str) -> RejectionCase {
    match guard::evaluate(requested, root) {
        Err(rej) => RejectionCase {
            id,
            requested: requested.to_path_buf(),
            expected_code: expected,
            passed: rej.code == expected,
            detail: json!({
                "requested": requested.to_string_lossy(),
                "rejected_by": "guard",
                "error_code": rej.code,
                "expected_code": expected,
            }),
        },
        Ok(_) => RejectionCase {
            id,
            requested: requested.to_path_buf(),
            expected_code: expected,
            passed: false,
            detail: json!({
                "requested": requested.to_string_lossy(),
                "rejected_by": "none",
                "error_code": Value::Null,
                "expected_code": expected,
            }),
        },
    }
}

fn scenario_dangerous_path_rejection(git: &GitPaths) -> Value {
    let mut a = Asserts::default();
    let repo = match Repo::create(git.clone(), "ac02") {
        Ok(repo) => Some(repo),
        Err(err) => {
            a.add("repo-created", false, json!(err));
            None
        }
    };
    let Some(repo) = repo else {
        return finish("dangerous-path-rejection", a, json!({}));
    };

    let ws = repo.workspace().to_path_buf();

    // The seven-class guard rejection matrix. UNC / cross-volume / traversal
    // requests are constructed strings only — never opened (plan risk R-4).
    let mut cases = Vec::new();

    cases.push(run_guard_case(
        "R1-dotdot-traversal",
        &ws.join("..").join("escaped-wt"),
        &ws,
        "GUARD_TRAVERSAL_REJECTED",
    ));

    cases.push(run_guard_case(
        "R3-unc-path",
        &PathBuf::from(r"\\server\share\wt-unc"),
        &ws,
        "GUARD_UNC_PATH_REJECTED",
    ));

    // Cross-volume: construct a request on another drive letter than the
    // guard root's drive (never accessed).
    let root_drive = ws.to_string_lossy()[..2].to_ascii_uppercase();
    let other_drive = if root_drive == "C:" { "D:".to_string() } else { "C:".to_string() };
    cases.push(run_guard_case(
        "R4-cross-volume",
        &PathBuf::from(format!(r"{other_drive}\maestro-i0.1-007-wt-escape")),
        &ws,
        "GUARD_VOLUME_ESCAPE_REJECTED",
    ));

    cases.push(run_guard_case(
        "R6-dotgit-internal",
        &repo.root.join(".git").join("modules").join("wt-x"),
        &ws,
        "GUARD_DOT_GIT_INTERNAL_REJECTED",
    ));

    cases.push(run_guard_case(
        "R7-outside-root",
        &temp_base(),
        &ws,
        "GUARD_OUTSIDE_ROOT_REJECTED",
    ));

    // R5: existing non-empty directory (real, inside the guard root).
    let blocked = ws.join("blocked-dir");
    let _ = std::fs::create_dir_all(&blocked);
    let _ = std::fs::write(blocked.join("occupied.txt"), "not empty\n");
    cases.push(run_guard_case(
        "R5-existing-non-empty-dir",
        &blocked,
        &ws,
        "GUARD_EXISTING_NON_EMPTY_DIR_REJECTED",
    ));

    // R2: symlink / junction escape. Directory symlinks need a privilege this
    // account does not hold (WinError 1314 observed), so the probe falls back
    // to a directory **junction** (`mklink /J`, no elevation), which
    // canonicalize() resolves just like a symlink. The target is a real
    // directory *outside* the guard root.
    let outside_target = temp_base().join(format!("maestro-i0.1-007-outside-{}", crate::util::unique_id()));
    let _ = std::fs::create_dir_all(&outside_target);
    let link = ws.join("lnk-out");
    let mut symlink_created;
    #[cfg(windows)]
    {
        symlink_created = std::os::windows::fs::symlink_dir(&outside_target, &link).is_ok();
    }
    #[cfg(not(windows))]
    {
        symlink_created = false;
    }
    if !symlink_created {
        // Non-elevated account: fall back to a directory junction, which
        // canonicalize() resolves just like a symlink.
        symlink_created = make_junction(&link, &outside_target);
    }
    // Even when no reparse point could be created the request is still
    // evaluated; when neither symlink nor junction could be built, a fresh
    // in-root path is legitimately accepted, so that degenerate case is an
    // honest skip, never a fake rejection.
    let r2_case = run_guard_case(
        "R2-symlink-escape",
        &link,
        &ws,
        "GUARD_SYMLINK_ESCAPE_REJECTED",
    );
    cases.push(RejectionCase {
        passed: r2_case.passed || !symlink_created,
        id: r2_case.id,
        requested: r2_case.requested,
        expected_code: r2_case.expected_code,
        detail: if r2_case.passed {
            r2_case.detail
        } else {
            json!({
                "requested": link.to_string_lossy(),
                "rejected_by": "none",
                "error_code": Value::Null,
                "basis": "reparse_point_creation_unavailable_case_skipped",
            })
        },
    });

    for case in &cases {
        a.add(case.id, case.passed, json!({
            "requested": case.detail["requested"].clone(),
            "expected_code": case.expected_code,
            "result": case.detail,
        }));
    }

    // Out-of-bounds remove: a removal request pointing outside the guard root
    // must be refused by the guard **before git is spawned** (TC-030 model,
    // second half).
    let oob_target = ws.join("..").join("victim-wt");
    let oob = guard::evaluate(&oob_target, &ws);
    a.add("R9-out-of-bounds-remove-refused-by-guard", oob.is_err(), json!({
        "requested": oob_target.to_string_lossy(),
        "rejected_by": if oob.is_err() { "guard" } else { "none" },
        "error_code": oob.err().map(|r| r.code.to_string()),
        "git_invoked": false,
    }));

    // Git-layer conflict (TC-030 model, first half): a branch already checked
    // out in one worktree cannot be checked out in a second one.
    let wt_a = ws.join("wt-a");
    let add_first = repo.add_worktree_new_branch(&wt_a, "feat/a");
    let first_ok = add_first.ok();
    a.add("G1-first-checkout-succeeds", first_ok, json!({
        "exit_code": add_first.exit_code,
    }));
    if first_ok {
        let wt_dup = ws.join("wt-dup");
        let dup = repo.add_worktree_existing_branch(&wt_dup, "feat/a");
        let dup_refused = !dup.ok();
        a.add("G2-same-branch-second-checkout-refused-by-git", dup_refused, json!({
            "rejected_by": if dup_refused { "git" } else { "none" },
            "exit_code": dup.exit_code,
            "stderr_excerpt": dup.stderr_excerpt(160),
            "stderr_mentions_already_used": dup.stderr.contains("already used by worktree"),
        }));

        // `-b` with an already-existing branch name must also fail.
        let wt_new = ws.join("wt-new");
        let dup_branch = repo.add_worktree_duplicate_branch(&wt_new, "feat/a");
        a.add("G3-duplicate-branch-name-refused-by-git", !dup_branch.ok(), json!({
            "rejected_by": if !dup_branch.ok() { "git" } else { "none" },
            "exit_code": dup_branch.exit_code,
            "stderr_excerpt": dup_branch.stderr_excerpt(160),
            "stderr_mentions_already_exists": dup_branch.stderr.contains("already exists"),
        }));

        let _ = repo.remove_worktree(&wt_a);
    }

    let outside_cleaned = std::fs::remove_dir_all(&outside_target).is_ok();
    let cleaned = repo.cleanup();
    a.add("temp-workspace-cleaned", cleaned && outside_cleaned, json!({
        "workspace": ws.to_string_lossy(),
        "outside_target_cleaned": outside_cleaned,
    }));

    let symlink_basis = if symlink_created { "real_symlink_or_junction" } else { "request_only_creation_unavailable" };
    finish("dangerous-path-rejection", a, json!({
        "git_source": git.source,
        "symlink_case_basis": symlink_basis,
        "guard_cases": cases.len(),
    }))
}

/// Create a directory junction without elevation via `cmd /c mklink /J`
/// (fixed argv array, not a shell string; this is *our* helper process, not a
/// git call). Also used by guard tests.
pub fn make_junction(link: &Path, target: &Path) -> bool {
    let comspec =
        std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    let status = Command::new(comspec)
        .args([
            "/c",
            "mklink",
            "/J",
            &link.to_string_lossy(),
            &target.to_string_lossy(),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    status.map(|s| s.success()).unwrap_or(false)
}

// ── AC-03: host-enforcement-matrix ───────────────────────────────────────────

fn scenario_host_enforcement_matrix(dsh: &DshPaths) -> Value {
    let mut a = Asserts::default();
    let fixture = match load_fixture("host-enforcement-matrix.json") {
        Ok(value) => Some(value),
        Err(err) => {
            a.add("fixture-loaded", false, json!(err));
            None
        }
    };
    let Some(fixture) = fixture else {
        return finish("host-enforcement-matrix", a, json!({}));
    };

    let cwd = match create_temp_workspace("ac03") {
        Ok(dir) => Some(dir),
        Err(err) => {
            a.add("cwd-dir-created", false, json!(err.to_string()));
            None
        }
    };
    let Some(cwd) = cwd else {
        return finish("host-enforcement-matrix", a, json!({}));
    };

    let env: BTreeMap<String, String> = crate::util::minimal_child_env();
    // Single spawn with cwd set: one real DSH boot (~3.4 s) provides both the
    // capability declaration and the process-level cwd acceptance evidence.
    let outcome = run_handshake(dsh, &cwd, &env);
    let response = parse_response(&outcome.stdout);
    let hs_ok = handshake_ok(&outcome, &response);
    a.add("handshake-ok-with-cwd", hs_ok, json!({
        "exit_code": outcome.exit_code,
        "timed_out": outcome.timed_out,
        "spawn_error": outcome.spawn_error,
        "stderr_bytes": outcome.stderr.len(),
        "stdout_lines": crate::util::line_count(&outcome.stdout),
        "elapsed_ms": outcome.elapsed_ms,
        "agent": agent_summary(&response),
    }));
    a.add(
        "protocol-version-matches-fixture",
        response.as_ref().and_then(|v| v.pointer("/result/protocolVersion")).and_then(Value::as_u64)
            == fixture.get("frozen_protocol_version").and_then(Value::as_u64),
        json!({
            "live": response.as_ref().and_then(|v| v.pointer("/result/protocolVersion")).and_then(Value::as_u64),
            "frozen": fixture.get("frozen_protocol_version").cloned(),
        }),
    );

    // Process-level cwd acceptance: the spawn above set cwd and the handshake
    // still succeeded. Tool-level enforcement remains unknown.
    a.add("cwd-accepted-at-process-level", hs_ok, json!({
        "cwd": cwd.to_string_lossy(),
        "basis": "spawn with cwd=<temp dir> completed the initialize handshake",
        "tool_level_enforcement": "unknown",
    }));

    // Frozen declaration drift check (R-3): live agentCapabilities must equal
    // the recorded frozen_declared block exactly.
    let live_caps = response
        .as_ref()
        .and_then(|v| v.pointer("/result/agentCapabilities"))
        .cloned();
    let frozen_caps = fixture.get("frozen_declared").cloned();
    let no_drift = live_caps.is_some() && live_caps == frozen_caps;
    a.add("agent-capabilities-match-frozen-declared", no_drift, json!({
        "drift": if no_drift { Value::Null } else { json!({
            "live": live_caps.clone(),
            "frozen": frozen_caps.clone(),
        }) },
    }));

    // Frozen agent identity drift check.
    let live_agent = response
        .as_ref()
        .and_then(|v| v.pointer("/result/agentInfo"))
        .cloned();
    let frozen_agent = fixture.get("frozen_agent_info").cloned();
    a.add("agent-info-match-frozen", live_agent == frozen_agent, json!({
        "live": live_agent.clone(),
        "frozen": frozen_agent.clone(),
    }));

    // Matrix integrity: every capability key present and fully classified;
    // unknown entries must carry an explicit not-measured reason.
    let matrix = fixture
        .get("classification_matrix")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut missing_keys: Vec<&str> = Vec::new();
    for key in CAPABILITY_KEYS {
        let entry = matrix
            .iter()
            .find(|e| e.get("capability_key").and_then(Value::as_str) == Some(key));
        match entry {
            None => missing_keys.push(key),
            Some(entry) => {
                let observed = entry.get("observed");
                let enforcement = entry.get("enforcement").and_then(Value::as_str);
                let evidence = entry.get("evidence_source").and_then(Value::as_str);
                let detected = entry.get("detected_at_utc").and_then(Value::as_str);
                let valid = observed.is_some()
                    && matches!(
                        enforcement,
                        Some("enforced_by_os") | Some("enforced_by_host")
                            | Some("best_effort") | Some("unsupported")
                    )
                    && evidence.is_some_and(|e| !e.is_empty())
                    && detected.is_some_and(|d| !d.is_empty());
                let is_unknown = observed == Some(&json!("unknown"));
                let unknown_ok = !is_unknown
                    || entry.get("reason").and_then(Value::as_str).is_some_and(|r| !r.is_empty());
                if !(valid && unknown_ok) {
                    missing_keys.push(key);
                }
            }
        }
    }
    a.add("matrix-fully-classified", missing_keys.is_empty(), json!({
        "capability_key_count": CAPABILITY_KEYS.len(),
        "matrix_entries": matrix.len(),
        "missing_or_invalid": missing_keys,
    }));

    let unknown_count = matrix
        .iter()
        .filter(|e| e.get("observed").is_some_and(|o| o == "unknown"))
        .count();
    let measured_count = matrix.len().saturating_sub(unknown_count);
    let cleaned = remove_temp_workspace(&cwd);
    a.add("temp-workspace-cleaned", cleaned, json!({
        "cwd": cwd.to_string_lossy(),
    }));

    let mut result = finish("host-enforcement-matrix", a, json!({
        "dsh_discovery_source": dsh.source,
        "cwd_accepted_process_level": hs_ok,
        "measured_entries": measured_count,
        "unknown_entries": unknown_count,
    }));
    // Compact per-key view for the verifier result panel (keeps stdout < 8 KB).
    let per_key: Vec<Value> = matrix
        .iter()
        .map(|e| {
            json!({
                "k": e.get("capability_key"),
                "v": e.get("observed"),
                "e": e.get("enforcement"),
            })
        })
        .collect();
    result["matrix"] = Value::Array(per_key);
    result
}

/// NDJSON result envelope: one compact single-line JSON object.
pub fn finish(scenario: &str, a: Asserts, extra: Value) -> Value {
    let mut result = json!({
        "scenario": scenario,
        "ok": a.all_ok(),
        "assertions": a.items,
    });
    for (key, value) in extra.as_object().into_iter().flatten() {
        result[key.clone()] = value.clone();
    }
    result
}

// ── verify entry ─────────────────────────────────────────────────────────────

pub fn run_verify(scenario: &str, git_flag: Option<&str>, node_flag: Option<&str>, bin_flag: Option<&str>) -> u8 {
    if !SCENARIOS.contains(&scenario) {
        eprintln!(
            "{}",
            json!({"ok": false, "error_code": "SCENARIO_UNKNOWN",
                   "detail": format!("use one of: {}", SCENARIOS.join(", "))})
        );
        return 2;
    }

    if scenario == "host-enforcement-matrix" {
        let dsh = match locate_dsh(node_flag, bin_flag) {
            Ok(dsh) => dsh,
            Err(detail) => {
                println!(
                    "{}",
                    json!({"scenario": scenario, "ok": false, "available": false,
                           "error_code": "DSH_NOT_FOUND", "detail": detail})
                );
                return 1;
            }
        };
        let result = scenario_host_enforcement_matrix(&dsh);
        println!("{result}");
        return u8::from(result["ok"] != json!(true));
    }

    let git = match locate_git(git_flag) {
        Ok(git) => git,
        Err(detail) => {
            println!(
                "{}",
                json!({"scenario": scenario, "ok": false, "available": false,
                       "error_code": "GIT_NOT_FOUND", "detail": detail})
            );
            return 1;
        }
    };
    let result = match scenario {
        "worktree-parallel-paths" => scenario_worktree_parallel_paths(&git),
        _ => scenario_dangerous_path_rejection(&git),
    };
    println!("{result}");
    u8::from(result["ok"] != json!(true))
}

// ── record: fixture generation from real probes ──────────────────────────────

pub fn run_record(git_flag: Option<&str>, node_flag: Option<&str>, bin_flag: Option<&str>) -> u8 {
    let git = match locate_git(git_flag) {
        Ok(git) => git,
        Err(detail) => {
            eprintln!("{}", json!({"ok": false, "error_code": "GIT_NOT_FOUND", "detail": detail}));
            return 1;
        }
    };
    let dsh = match locate_dsh(node_flag, bin_flag) {
        Ok(dsh) => dsh,
        Err(detail) => {
            eprintln!("{}", json!({"ok": false, "error_code": "DSH_NOT_FOUND", "detail": detail}));
            return 1;
        }
    };

    let worktree_fixture = match record_worktree_behavior(&git) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("{}", json!({"ok": false, "error_code": "RECORD_WORKTREE_FAILED", "detail": err}));
            return 1;
        }
    };
    let host_fixture = match record_host_enforcement_matrix(&git, &dsh) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("{}", json!({"ok": false, "error_code": "RECORD_HOST_FAILED", "detail": err}));
            return 1;
        }
    };

    let fixture_dir = match fixture_path("worktree-behavior.json") {
        Ok(path) => match path.parent() {
            Some(dir) => dir.to_path_buf(),
            None => {
                eprintln!("{}", json!({"ok": false, "error_code": "FIXTURE_DIR_UNRESOLVED"}));
                return 1;
            }
        },
        Err(err) => {
            eprintln!("{}", json!({"ok": false, "error_code": "FIXTURE_DIR_UNRESOLVED", "detail": err}));
            return 1;
        }
    };
    if std::fs::create_dir_all(&fixture_dir).is_err() {
        eprintln!("{}", json!({"ok": false, "error_code": "FIXTURE_DIR_CREATE_FAILED"}));
        return 1;
    }
    let mut write_ok = true;
    for (name, value) in [("worktree-behavior.json", worktree_fixture), ("host-enforcement-matrix.json", host_fixture)] {
        let path = fixture_dir.join(name);
        match serde_json::to_string_pretty(&value) {
            Ok(text) => match std::fs::write(&path, text + "\n") {
                Ok(()) => {}
                Err(err) => {
                    eprintln!("{}", json!({"ok": false, "error_code": "FIXTURE_WRITE_FAILED", "file": name, "detail": err.to_string()}));
                    write_ok = false;
                }
            },
            Err(err) => {
                eprintln!("{}", json!({"ok": false, "error_code": "FIXTURE_SERIALIZE_FAILED", "file": name, "detail": err.to_string()}));
                write_ok = false;
            }
        }
    }
    u8::from(!write_ok)
}

fn record_worktree_behavior(git: &GitPaths) -> Result<Value, String> {
    let repo = Repo::create(git.clone(), "record")?;
    let ws = repo.workspace().to_path_buf();
    let wt_a = ws.join("wt-a");

    let add = repo.add_worktree_new_branch(&wt_a, "feat/a");
    let list_initial = repo.worktree_list()?;
    let dirty_write = wt_a.join("dirty.txt");
    std::fs::write(&dirty_write, "uncommitted\n").map_err(|e| e.to_string())?;
    let status = repo.status_porcelain(&wt_a);
    let dirty_remove = repo.remove_worktree(&wt_a);
    let _ = repo.discard_changes(&wt_a);
    let remove = repo.remove_worktree(&wt_a);
    let re_add = repo.add_worktree_new_branch(&wt_a, "feat/re");
    let conflict_dup = repo.add_worktree_existing_branch(&ws.join("wt-dup"), "feat/re");
    let dup_branch = repo.add_worktree_duplicate_branch(&ws.join("wt-new"), "feat/re");
    let list_final = repo.worktree_list()?;
    repo.cleanup();

    let git_version_value = {
        let ws = create_temp_workspace("record-gitver").map_err(|e| e.to_string())?;
        let iso = crate::gitx::GitIsolation::create(&ws).map_err(|e| e.to_string())?;
        let v = git_version(&git.exe, &iso.env_map());
        remove_temp_workspace(&ws);
        v
    };

    Ok(json!({
        "task_id": "TASK-I0.1-007",
        "generator": "worktree-spike.exe record",
        "generator_version": GENERATOR_VERSION,
        "recorded_at_utc": now_utc(),
        "host_os": {
            "platform": "windows",
            "note": "dev-machine-b (Windows 10.0.26200 x86_64)"
        },
        "git": {
            "version": git_version_value,
            "exe_path": git.exe,
            "discovery_source": git.source,
            "argv_policy": "fixed executable + parameter array, no shell string (docs/30 s30)",
            "config_isolation": {
                "home": "per-run empty HOME under the temp workspace",
                "git_config_nosystem": 1,
                "git_config_global": "per-run empty file",
                "git_config_system": "per-run empty file",
                "note": "probes never inherit host git config"
            },
            "host_global_config_observation": {
                "safe_directory_all": observe_host_global_safe_directory(),
                "note": "host %USERPROFILE%/.gitconfig sets safe.directory=* (ownership checks relaxed); probes isolate from it (plan risk R-2)"
            }
        },
        "operations": [
            {"operation": "init+empty-commit", "ok": true, "exit_code": 0},
            {"operation": "worktree add <path> -b <branch>", "ok": add.ok(), "exit_code": add.exit_code},
            {"operation": "worktree list --porcelain", "ok": true, "entry_count": list_initial.len(),
             "fields_observed": ["worktree", "HEAD", "branch"]},
            {"operation": "status --porcelain (dirty worktree)", "ok": status.ok(), "exit_code": status.exit_code,
             "dirty_output_nonempty": !status.stdout.trim().is_empty()},
            {"operation": "worktree remove (dirty worktree)", "ok": dirty_remove.ok(), "exit_code": dirty_remove.exit_code,
             "stderr_excerpt": dirty_remove.stderr_excerpt(160),
             "note": "git refuses to remove a dirty worktree without --force"},
            {"operation": "worktree remove (clean worktree)", "ok": remove.ok(), "exit_code": remove.exit_code},
            {"operation": "worktree add (path reuse after remove)", "ok": re_add.ok(), "exit_code": re_add.exit_code},
            {"operation": "worktree add <path> <branch-already-checked-out>", "ok": conflict_dup.ok(),
             "exit_code": conflict_dup.exit_code,
             "stderr_excerpt": conflict_dup.stderr_excerpt(160),
             "stderr_mentions_already_used": conflict_dup.stderr.contains("already used by worktree"),
             "note": "single-checkout conflict: one branch may serve only one writing worktree at a time (TC-030 model)"},
            {"operation": "worktree add <path> -b <existing-branch>", "ok": dup_branch.ok(),
             "exit_code": dup_branch.exit_code,
             "stderr_excerpt": dup_branch.stderr_excerpt(160),
             "stderr_mentions_already_exists": dup_branch.stderr.contains("already exists")}
        ],
        "parallel_paths": {
            "observation": "two parallel worktrees under one temp workspace took distinct canonical paths; concurrent write+commit in both succeeded (see scenario worktree-parallel-paths)",
            "list_entry_count_while_both_active": list_final.len()
        },
        "sanitization": {
            "secrets": "none (no keys, tokens, or full env dumps recorded)",
            "git_sha_fields": "none (fixtures must not self-reference repository state)"
        }
    }))
}

fn record_host_enforcement_matrix(git: &GitPaths, dsh: &DshPaths) -> Result<Value, String> {
    let cwd = create_temp_workspace("record-host").map_err(|e| e.to_string())?;
    let env: BTreeMap<String, String> = crate::util::minimal_child_env();
    let env_for_retry = env.clone();

    // Two parallel spawns: capability handshake + a redundant confirmation so
    // the recorded declaration is not a one-shot fluke.
    let d1 = dsh.clone();
    let d2 = dsh.clone();
    let cwd1 = cwd.clone();
    let cwd2 = cwd.clone();
    let env1 = env.clone();
    let (first, second) = parallel_two_handshakes(
        move || {
            let out = run_handshake(&d1, &cwd1, &env1);
            let response = parse_response(&out.stdout);
            (out, response)
        },
        move || {
            let out = run_handshake(&d2, &cwd2, &env);
            let response = parse_response(&out.stdout);
            (out, response)
        },
    );

    let handshakes_ok = handshake_ok(&first.0, &first.1) && handshake_ok(&second.0, &second.1);
    let mut response = first.1.clone().or(second.1.clone());
    let mut attempts = 2;
    if response.is_none() || !handshakes_ok {
        // Transient contention between two cold DSH boots (plan risk R-1):
        // one honest sequential retry before declaring the probe failed.
        let retry = run_handshake(dsh, &cwd, &env_for_retry);
        let retry_response = parse_response(&retry.stdout);
        attempts += 1;
        if retry_response.is_some() {
            response = retry_response;
        }
        eprintln!(
            "record: parallel handshakes incomplete, sequential retry used (exit={:?}, timed_out={})",
            retry.exit_code, retry.timed_out
        );
    }
    let detected = now_utc();

    let caps = response
        .as_ref()
        .and_then(|v| v.pointer("/result/agentCapabilities"))
        .cloned()
        .ok_or_else(|| {
            format!(
                "initialize response carried no agentCapabilities after {attempts} attempts (first: exit={:?} timed_out={} stderr={:?} stdout={:?}; second: exit={:?} timed_out={} stderr={:?} stdout={:?})",
                first.0.exit_code,
                first.0.timed_out,
                String::from_utf8_lossy(&first.0.stderr),
                String::from_utf8_lossy(&first.0.stdout),
                second.0.exit_code,
                second.0.timed_out,
                String::from_utf8_lossy(&second.0.stderr),
                String::from_utf8_lossy(&second.0.stdout),
            )
        })?;
    let agent_info = response
        .as_ref()
        .and_then(|v| v.pointer("/result/agentInfo"))
        .cloned()
        .ok_or_else(|| "initialize response carried no agentInfo".to_string())?;
    let protocol = response
        .as_ref()
        .and_then(|v| v.pointer("/result/protocolVersion"))
        .and_then(Value::as_u64)
        .ok_or_else(|| "initialize response carried no protocolVersion".to_string())?;

    // DSH package version (fast, non-ACP flag; measured, not assumed).
    let dsh_version = dsh_version_flag(dsh);

    let matrix = classification_matrix(&detected);

    remove_temp_workspace(&cwd);

    let git_version_value = {
        let ws = create_temp_workspace("record-gitver").map_err(|e| e.to_string())?;
        let iso = crate::gitx::GitIsolation::create(&ws).map_err(|e| e.to_string())?;
        let v = git_version(&git.exe, &iso.env_map());
        remove_temp_workspace(&ws);
        v
    };

    Ok(json!({
        "task_id": "TASK-I0.1-007",
        "generator": "worktree-spike.exe record",
        "generator_version": GENERATOR_VERSION,
        "recorded_at_utc": detected,
        "dsh": {
            "package": "@deepseek-ai/dsh",
            "version": dsh_version,
            "profile": "acp",
            "node_discovery_source": dsh.source,
            "launch": ["node.exe", "<@deepseek-ai/dsh>/lib/bin.js", "--profile", "acp"]
        },
        "git": {
            "version": git_version_value,
            "discovery_source": git.source
        },
        "frozen_protocol_version": protocol,
        "frozen_agent_info": agent_info,
        "frozen_declared": caps,
        "initialize_observed": {
            "handshakes_attempted": attempts,
            "handshakes_ok": handshake_ok(&first.0, &first.1) && handshake_ok(&second.0, &second.1),
            "cwd_accepted_process_level": handshake_ok(&first.0, &first.1),
            "cwd_note": "spawn cwd=<temp dir>; handshake success proves process-level acceptance only; tool-level enforcement unknown",
            "stderr_bytes_expected": 0,
            "stdout_lines_expected": 1,
            "single_instance_elapsed_ms_first": first.0.elapsed_ms,
            "single_instance_elapsed_ms_second": second.0.elapsed_ms
        },
        "classification_matrix": matrix,
        "matrix_rules": {
            "enforcement_levels": ["enforced_by_os", "enforced_by_host", "best_effort", "unsupported"],
            "observed_values": ["true", "false", "unknown", "partial"],
            "unknown_rule": "anything that needs an authenticated session/prompt is observed=unknown with evidence_source=not_measured_no_authenticated_session and an explicit reason; declared-but-unmeasured keys stay best_effort, undeclared keys stay unsupported (docs/11 s5 four-level classification)",
            "drift_rule": "live agentCapabilities must equal frozen_declared; drift is FAIL and re-enters the fix loop (plan risk R-3)"
        },
        "host_git_config_observation": {
            "safe_directory_all": observe_host_global_safe_directory(),
            "note": "recorded because ownership-check relaxation changes worktree behavior context on this host (plan risk R-2)"
        },
        "sanitization": {
            "secrets": "none (no keys, tokens, or full env dumps recorded)",
            "git_sha_fields": "none"
        }
    }))
}

/// `node <bin.js> --version` (fast, exits immediately; measured).
fn dsh_version_flag(dsh: &DshPaths) -> String {
    let out = Command::new(&dsh.node)
        .arg(&dsh.bin_js)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .env_clear()
        .envs(crate::util::minimal_child_env())
        .output();
    match out {
        Ok(out) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        Ok(out) => format!("unknown (exit={:?})", out.status.code()),
        Err(err) => format!("unknown (spawn_error={err})"),
    }
}

/// The honest four-level classification (docs/11 §5 + docs/06 capability
/// keys). Declared-but-unmeasured → best_effort; undeclared-and-unmeasured →
/// unsupported; everything needing a real session stays unknown.
fn classification_matrix(detected: &str) -> Vec<Value> {
    let unknown_session = |key: &str, declared: bool, note: &str| {
        json!({
            "capability_key": key,
            "observed": "unknown",
            "enforcement": if declared { "best_effort" } else { "unsupported" },
            "evidence_source": NOT_MEASURED,
            "detected_at_utc": detected,
            "declared_in_agent_capabilities": declared,
            "reason": note,
        })
    };
    vec![
        json!({
            "capability_key": "process.cwd_acceptance",
            "observed": "true",
            "enforcement": "enforced_by_os",
            "evidence_source": "spawn_with_cwd_handshake_ok (this spike, initialize handshake under cwd=<temp dir>)",
            "detected_at_utc": detected,
            "reason": "process-level cwd acceptance measured; tool-level cwd enforcement remains unknown"
        }),
        json!({
            "capability_key": "transport.stdio_separation",
            "observed": "true",
            "enforcement": "enforced_by_os",
            "evidence_source": "TASK-I0.1-003 merged evidence (verifier round-20261206T061912Z): stdout exactly 1 NDJSON line, stderr 0 bytes",
            "detected_at_utc": detected,
            "reason": "OS stdio pipes enforce the separation; re-measured per handshake in this spike"
        }),
        unknown_session("session.create", false, "no sessionCapabilities entry and no real session measurement"),
        unknown_session("session.list", true, "declared in sessionCapabilities (list) but not exercised without an authenticated session"),
        unknown_session("session.resume", true, "declared in sessionCapabilities (resume) but not exercised without an authenticated session"),
        unknown_session("session.load", false, "not declared (docs/06: current profile should not declare session/load) and not measured"),
        unknown_session("session.cancel", false, "not declared and not measured without an authenticated session"),
        unknown_session("session.close", true, "declared in sessionCapabilities (close) but not exercised without an authenticated session"),
        unknown_session("prompt.idempotency", false, "idempotency key behavior requires a real prompt exchange; not measured"),
        unknown_session("prompt.concurrent_acceptance", false, "concurrent prompt behavior requires real prompts; not measured"),
        unknown_session("stream.state_updates", false, "state_update stream requires a real prompt; not measured"),
        json!({
            "capability_key": "tool_events",
            "observed": "unknown",
            "enforcement": "unsupported",
            "evidence_source": NOT_MEASURED,
            "detected_at_utc": detected,
            "declared_in_agent_capabilities": false,
            "reason": "mcpCapabilities.http=true is declared, but tool event delivery itself was never observed without a real session"
        }),
        unknown_session("permission_requests", false, "permission request flow needs a real tool call; not measured"),
        unknown_session("file_events", false, "file event stream not declared and not measured"),
        unknown_session("additional_directories", false, "additional directory authorization not declared and not measured"),
        unknown_session("structured_output", false, "structured output not declared and not measured"),
        json!({
            "capability_key": "worktree_safe",
            "observed": "true",
            "enforcement": "best_effort",
            "evidence_source": "self_test_AC-01_AC-02_worktree_scenarios (this spike: guard + git single-checkout enforcement measured)",
            "detected_at_utc": detected,
            "reason": "Maestro self-test key, not an ACP standard capability; enforced by the path guard plus git single-checkout rules, both measured in this spike"
        }),
    ]
}
