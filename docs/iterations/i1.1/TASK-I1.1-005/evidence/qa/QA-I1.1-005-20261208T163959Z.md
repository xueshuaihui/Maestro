# QA Report — TASK-I1.1-005 (independent QA Verifier)

| Field | Value |
|---|---|
| `qa_id` | `QA-I1.1-005-20261208T163959Z` |
| `tested_head_sha` | `a572853fff0386807d83e23357908effd1a1f701` |
| PR | [#70](https://github.com/xueshuaihui/Maestro/pull/70) — `feat(i1.1-005): SQLite connection, migration runner and backup store` |
| Base | `main` @ `4f71f57` |
| Worktree | `C:/Users/xuesh/.maestro/worktrees/w-qa-005` (detached @ SHA, clean) |
| Role | Independent QA Verifier (`docs/templates/roles/qa-verifier.md`) |
| Date (UTC) | 2026-12-08T16:39:59Z → 2026-12-08T16:43:43Z |
| Host | Windows 10.0.26200 x86_64; `cargo`/`rustc` 1.100.1; `x86_64-pc-windows-gnu`; MinGW `cc` from `C:/msys64/mingw64/bin` |
| Python | 3.12.14 (PyYAML 6.0.4, jsonschema 4.26.0) |

Gates owned by QA: **`G-AUTO` (`automated_unit_lint_typecheck`)** and **`G-INT` (`integration_contract_regression`)**.
`G-CLIENT` is **not mine** and is **DEFERRED** by `PCR-I1.1-005-001` (A′) to `TASK-I1.1-016`; it is not counted as a QA pass anywhere below.

---

## 1. Command table (command | cwd | exit | verdict)

All cargo commands ran with cwd `src-tauri` (workspace manifest lives there). Python gates ran at repo root unless noted.

| # | Command | cwd | exit | verdict |
|---|---|---|---|---|
| 1 | `cargo fmt --all --check` | `src-tauri` | 0 | **PASS** (no diff) |
| 2 | `cargo clippy --workspace --all-targets -- -D warnings` | `src-tauri` | 0 | **PASS** (`Finished dev profile … in 2.64s`, no warnings) |
| 3 | `cargo test --workspace` | `src-tauri` | 0 | **PASS** (74 passed / 0 failed / 0 ignored) |
| 4 | `python3 tests/test_schema_invariants.py` | repo root | 0 | **PASS** (`ALL INVARIANT TESTS PASSED`, `foreign_key_check []`) |
| 5 | `python3 scripts/check_licenses.py` | repo root | 1 → 0 | **PASS after env fix.** First run exit 1: `no node packages under src/node_modules — run pnpm install first`. Ran CI's own setup step `pnpm install --frozen-lockfile` (cwd `src`, exit 0, 194 pkgs), re-ran → exit 0: `Rust: 7 local members, 21 pinned third-party`. Not a code defect — missing local env precondition. |
| 6 | `python3 scripts/lint_sql.py` | repo root | 0 | **PASS** (`6 file(s)` = root 0001–0004 + `preflight_v1_2.sql` + infra `0001_baseline.sql`) |
| 7 | `python3 tests/test_document_contracts.py` | repo root | 0 | **PASS** (`commands=139 events=60 schema_defs=232 tasks=132 cards=132 requirements=91 tests=108 pages=30`) |
| 8 | `python3 tests/test_doc_encoding.py` | repo root | 0 | **PASS** (`2238 files`, 208 binary payloads skipped) |
| 9 | `python3 tests/test_task_readiness.py` | repo root | 0 | **PASS** (`132 spec_ready=132 lifecycle_claimed=1 lifecycle_completed=13`) |
| 10 | `python3 tests/test_client_validation_contracts.py` | repo root | 0 | **PASS** (`tasks=132, scenarios=373, verification_methods=6`) |
| 11 | `python3 scripts/ci_plan_sync.py` | repo root (main CRLF worktree) | 1 | **CRLF ARTIFACT, not authoritative** — `cargo-lock.sha256 is stale: recorded=099d7fe1… actual=c5e3f85c…` (raw CRLF bytes). |
| 11-LF | `python3 scripts/ci_plan_sync.py` | `w-qa-005-lf` (LF checkout) | 0 | **PASS** (`17 steps mirror ci.yml, cargo.lock digest current`) — authoritative, matches CI (ubuntu/LF). |
| 12 | `python3 tests/test_ci_plan_sync_guard.py` | main CRLF worktree | 1 | **CRLF ARTIFACT (cascade of #11)** — `test_cli_documented_check_flag_is_accepted` expects 0. |
| 12-LF | `python3 tests/test_ci_plan_sync_guard.py` | `w-qa-005-lf` (LF checkout) | 0 | **PASS** (`disguised setup … step deleted from workflow+plan together are all rejected`) — authoritative. |
| 13 | `cd docs && sha256sum -c SHA256SUMS.txt` | `w-qa-005-lf/docs` | 0 | **PASS** — **254 OK, 0 FAILED** (throwaway LF worktree; never converted line endings in the main worktree) |
| 14 | `gh pr checks 70` | repo root | 0 | **PASS** — run `48108273617`, `headSha=a572853…`, 6/6 jobs `pass` (details §5) |
| 15 | cold build / lock digest / migrations / terminal version | `src-tauri` + fresh `CARGO_TARGET_DIR`; repo root | 0 | **PASS** (details §3–§4) |
| 16 | four targeted sqlite tests (§6) | `src-tauri` | 0 each | **PASS**, with coverage caveats F-001/F-002 |
| — | `CLIENT-TASK-I1.1-005-01/-02` | — | — | **NOT_RUN / DEFERRED** (approved A′; not QA's gate, not counted) |

### Test totals (gate 3)

| Target | passed | failed | ignored |
|---|---:|---:|---:|
| `maestro-adapters` | 14 | 0 | 0 |
| `maestro-application` | 4 | 0 | 0 |
| `maestro-daemon` | 3 | 0 | 0 |
| `maestro-domain` | 5 | 0 | 0 |
| `maestro-infrastructure` | 43 | 0 | 0 |
| `maestro-ipc` | 3 | 0 | 0 |
| `maestro-ports` | 2 | 0 | 0 |
| doc-tests (7 targets) | 0 | 0 | 0 |
| **Total** | **74** | **0** | **0** |

---

## 2. TC coverage mapping (honest judgement)

### TC-035 — Migration Upgrade — **COVERED (with gaps, see F-001/F-002)**

| Role | Concrete test names (all `sqlite::…::tests::`) |
|---|---|
| Success | `a_fresh_database_skips_the_v1_1_data_upgrade`; `the_migrated_schema_matches_the_contract_snapshot`; `a_v1_1_database_runs_the_data_upgrade_and_skips_the_bootstrap`; `upgrading_a_populated_database_snapshots_it_first` |
| Failure / conflict | `a_failing_migration_leaves_nothing_behind`; `editing_an_applied_migration_is_rejected`; `a_wrong_expected_version_fails_the_post_check`; `an_unknown_schema_version_is_not_guessed_at`; `a_migration_without_a_backup_store_is_refused_once_data_exists`; `a_renamed_migration_is_rejected_rather_than_skipped`; `an_undeclared_migration_is_rejected_rather_than_guessed` |
| Boundary (version matrix) | `a_fresh_database_skips_the_v1_1_data_upgrade` (empty→1.2→1.3→1.4, 0002 waived); `a_v1_1_database_runs_the_data_upgrade_and_skips_the_bootstrap` (V1.1 fixture, 0001 waived); `upgrading_a_populated_database_snapshots_it_first` (V1.3 fixture) |
| Recovery | `restore_brings_back_a_deleted_row`; `upgrading_a_populated_database_snapshots_it_first` (manual restore of pre-upgrade snapshot); backup negatives `snapshot_ids_are_never_overwritten`, `a_tampered_snapshot_is_rejected_before_it_is_used` |

Gaps (do **not** accept "the module is tested"):
- The failure-injection test does **not** assert that schema version / table set are unchanged (the exact wording of the plan's `output_contract`); its recovery assertion is a tautological substring. See **F-001**.
- The `recover(Some(backup))` path — failed upgrade on a **populated** DB restoring the pre-migration snapshot — has **no test at all**. See **F-002**.

### TC-105 — per-task real-client operation — **NOT COVERED (approved DEFERRED)**

- No automated test maps to it, by design.
- `G-CLIENT` scenarios `CLIENT-TASK-I1.1-005-01/-02` were **not executed** by me and are **not** counted as a pass.
- Authority: `PCR-I1.1-005-001` (`APPROVED`/`APPLIED`), A′ moves the gate to `TASK-I1.1-016`; evidence must read `gate_status=deferred_to_task_i1.1-016` + `backfill_head_sha`, never `PASS`.
- Verdict for this run: **DEFERRED / NOT_TESTED** (correctly excluded from QA verdict).

### TC-106 — fix → full re-verification loop — **PROCESS GATE, no unit test**

- No automated test can represent it. It is the obligation that any failure produces a Finding → Fix → **new Head SHA** → full matrix rerun.
- In this run **no fix was needed and no new SHA was produced**; all evidence above is bound to `a572853…`. The "new SHA invalidates old evidence" clause was not triggered.
- Honest status: **satisfied only for this SHA by construction of this matrix**; not independently testable as a unit test.

### TC-109 — Task Execution Plan V2 matrix — **COVERED for this plan, but CI guard is synthetic-only (F-003)**

- CI tests (`tests/test_client_validation_contracts.py`, `tests/test_agent_orchestration_contracts.py`) validate `task-execution-plan.schema.json` against an **inline synthesised** plan, **not** the on-disk plans.
- I independently validated the real `docs/iterations/i1.1/TASK-I1.1-005/TASK-EXECUTION-PLAN.yaml` with jsonschema `Draft202012Validator`: **0 errors**, `schema_version: 2`, exactly the six methods `{code_review, automated_unit_lint_typecheck, integration_contract_regression, real_client_operation, e2e_os_host, security_performance_accessibility}`, `G-CLIENT` applicability `required`, `G-E2E` `not_applicable` with reason. **This task's plan conforms.**
- Residual gap: no automated guard validates on-disk plan files. See **F-003**.

---

## 3. Cold-cache build proof (gate 15)

Goal: prove the pinned third-party set is genuinely self-sufficient, not accidentally served by a warm `target/`.

```
COLD_TARGET = C:\Users\xuesh\AppData\Local\Temp\maestro-cold-b442bb42   (fresh, empty)
cwd         = C:\Users\xuesh\.maestro\worktrees\w-qa-005\src-tauri
CARGO_TARGET_DIR = $COLD_TARGET
command     = cargo build --workspace
exit        = 0
result      = Finished `dev` profile [unoptimized + debuginfo] target(s) in 16.19s
```

- Compiled from zero: all 7 workspace crates + the third-party closure
  (`version_check, find-msvc-tools, typenum, shlex, vcpkg, pkg-config, fallible-streaming-iterator, fallible-iterator, cpufeatures, bitflags, smallvec, cfg-if, generic-array, cc, libsqlite3-sys, block-buffer, crypto-common, digest, sha2, rusqlite`).
- `src-tauri/Cargo.lock` has **28 `[[package]]` blocks = 7 local members + exactly 21 third-party**; the 21 match `scripts/check_licenses.py::PINNED_RUST_DEPENDENCIES` name-for-name and version-for-version (gate 5 exit 0).
- `libc@0.2.191` is in the inventory but is **not compiled on Windows** (unix cfg); 20 compiled here. This is expected, not a missing crate.

## 4. LF-normalised cargo-lock digest + schema/migrations consistency (gate 15)

```
recorded docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256 = 099d7fe1d42480d433881e274d6b037e80143249f941b7a41690a91695204d3b
main worktree raw bytes (CRLF) sha256                          = c5e3f85cc1c4aa3ac4ea6a6d9cfe12088754472fe9e2123bfa24feae014df601
main worktree CRLF→LF normalised sha256                        = 099d7fe1d42480d433881e274d6b037e80143249f941b7a41690a91695204d3b   ✅ == recorded
LF worktree raw bytes sha256 (5120 B, no CR)                   = 099d7fe1d42480d433881e274d6b037e80143249f941b7a41690a91695204d3b   ✅ == recorded
```

- `scripts/ci_plan_sync.py` hashes **raw bytes** (`hashlib.sha256(LOCK.read_bytes())`); it does not itself normalise. The "LF rule" is supplied by CI's LF checkout. Hence gate 11/12 are run in the throwaway LF worktree (`git -c core.autocrlf=false worktree add --detach`), which is the faithful equivalent of the ubuntu runner.
- Migrations parse/lint: `scripts/lint_sql.py` exit 0 over `migrations/*.sql` (0001–0004 + preflight) and the infra fixture. No migration drops `schema_meta`, so the migration ledger cannot be wiped mid-chain.
- Terminal schema version: runner `latest_published_version() == "1.4.0"` (asserted in `loads_every_published_migration_in_order`); `contracts/schema.sql` final statement is `INSERT OR REPLACE INTO schema_meta … ('schema_version','1.4.0')`; `the_migrated_schema_matches_the_contract_snapshot` asserts table/index/trigger/view sets **and** schema version equal between the migrated DB and `contracts/schema.sql`. **Match.**

## 5. LF checksum manifest result (gate 13)

```
cwd    = C:/Users/xuesh/.maestro/worktrees/w-qa-005-lf/docs   (detached @ a572853, LF checkout)
command= sha256sum -c SHA256SUMS.txt
exit   = 0
lines  = 254   OK = 254   FAILED = 0
```

## 6. CI evidence (gate 14)

- PR #70: `headRefOid = a572853fff0386807d83e23357908effd1a1f701` (**exact match**), `baseRefName = main`, `mergeStateStatus = CLEAN`, `state = OPEN`.
- `gh run view 48108273617`: `headSha = a572853fff0386807d83e23357908effd1a1f701`, `status = completed`, `conclusion = success`, `workflowName = ci`, `event = pull_request`, `createdAt = 2026-12-08T16:37:39Z`, URL `https://github.com/xueshuaihui/Maestro/actions/runs/48108273617`.

| Job | Conclusion | Duration |
|---|---|---|
| `toolchain pin` | **pass** | 31s |
| `rust workspace` | **pass** | 35s |
| `front-end workspace` | **pass** | 26s |
| `sql assets` | **pass** | 7s |
| `yaml and json contracts` | **pass** | 10s |
| `documentation guards` | **pass** | 14s |

All six job conclusions are `pass` and the run's `headSha` is the tested SHA.

## 7. Negative-path re-derivation (gate 16)

Each run with `cargo test -p maestro-infrastructure --lib <name> -- --exact --nocapture`, cwd `src-tauri`:

| Case | Test | Result |
|---|---|---|
| (a) failing migration leaves nothing behind | `sqlite::migrations::tests::a_failing_migration_leaves_nothing_behind` | `1 passed` / exit 0 |
| (b) bare file copy loses what Backup API keeps | `sqlite::backup::tests::a_file_copy_loses_what_the_backup_api_keeps` | `1 passed` / exit 0 |
| (c) restore refuses mismatched `expected_version` | `sqlite::backup::tests::restore_refuses_a_snapshot_whose_version_is_not_expected` | `1 passed` / exit 0 |
| (d) idempotent re-run | `sqlite::migrations::tests::a_second_run_reruns_nothing` | `1 passed` / exit 0 |

These pass, but see F-001/F-002: (a) passes **without** asserting the schema-invariance the plan claims, and the populated-DB recovery branch behind (a)'s intent is untested.

---

## 8. Findings

### F-001 — FINDING (Medium) — failure-injection test does not verify the claim it is named for; fresh-DB discard cannot succeed on Windows

- `a_failing_migration_leaves_nothing_behind` asserts only: error code `MigrationFailed`, `err.message().contains("recovery:")`, `is_marked_unstartable()`, marker contains `DB_MIGRATION_FAILED`.
- `"recovery:"` is emitted **unconditionally** by `MigrationRunner::migrate` (`format!("{}; recovery: {}; marker: {}", …)`), so that assertion passes whether recovery succeeded or failed. The test never calls `db.schema_version()` / `db.table_names()` / checks the file's absence.
- The failure is on a **fresh** DB (`fixture()` opens an empty DB), so `pre_migration_backup = None` and `recover()` runs `std::fs::remove_file(self.db.path())` **while the `Db` connection is still open**.
- Evidence this discard fails on Windows: bundled `libsqlite3-sys 0.40.0 / sqlite3.c` 3.54.1 `winOpen` sets `dwShareMode = FILE_SHARE_READ | FILE_SHARE_WRITE;` (**no** `FILE_SHARE_DELETE`); a direct probe on this host shows `os.remove` of a WAL DB file while the connection is open → `PermissionError [WinError 32]` (deleted only after `close()`).
- Consequence: on Windows the partial DB (`schema_meta` at `1.2.0`) is **left on disk**; only the `.unstartable` marker prevents use. That does fail closed, but the plan's `output_contract` "库文件的 schema version 与表集合保持不变" is not demonstrated and is likely violated on this platform. The test would pass against that broken outcome.
- Suggested (not applied, QA does not fix): assert `table_names()`/`schema_version()` after failure and assert the DB path is gone on a fresh-DB failure; make the recovery message machine-checkable rather than a substring.

### F-002 — FINDING (Medium) — populated-DB failed-upgrade → restore-from-backup path is untested

- `recover(Some(pre_migration_backup))` is the critical AC-02 path for real upgrades (V1.1/V1.2/V1.3 DBs): mark unstartable → restore the pre-migration snapshot → clear marker.
- No test injects a failure into a **populated** DB (`fresh_database == false`). `a_failing_migration_leaves_nothing_behind` uses a fresh DB; `a_wrong_expected_version_fails_the_post_check` starts fresh (so `pre_migration_backup == None`). `upgrading_a_populated_database_snapshots_it_first` restores **manually after success**, not through `recover`.
- Therefore the claim "failing upgrade leaves the schema version and table set unchanged" is unproven for the population that matters.

### F-003 — FINDING (Low) — TC-109 has no automated guard over on-disk plan files

- CI validates only the inline synthesised `valid_plan`; the real `TASK-EXECUTION-PLAN.yaml` files are not schema-checked by any wired test (the plan's own header documents this as pre-existing drift). I validated the 005 plan manually → 0 errors, so this task's plan is conformant, but the guard gap remains for the repo.

### F-004 — FINDING (Low) — "unknown schema version" returns an error without the unstartable marker

- When nothing is pending and the DB sits at an unknown version, `migrate` returns `PostCheckFailed` from the early-return branch **before** the marker/fail-closed logic; `an_unknown_schema_version_is_not_guessed_at` asserts only the code. The post-apply branch (`a_wrong_expected_version_fails_the_post_check`) does mark unstartable. The inconsistency means an unknown-version DB is rejected at the API but not durably flagged. Low impact (no mutation happened), but it diverges from the plan's "mark unstartable" wording.

No **DEFECT** is confirmed at product level by a failing gate; F-001/F-002 are evidence/coverage defects, F-001 with a probable Windows-only product consequence.

---

## 9. Gate verdicts

| Gate | Verdict |
|---|---|
| `G-AUTO` — automated_unit_lint_typecheck | **PASS** (fmt, clippy `-D warnings`, 74/74 tests, 7 python guards) |
| `G-INT` — integration_contract_regression | **PASS** (LF cargo-lock digest, ci-plan sync + guard, 254/254 docs manifest, cold build, migrations/terminal version, CI green on exact SHA) |
| `G-CLIENT` — real_client_operation | **NOT_RUN — DEFERRED** to `TASK-I1.1-016` by `PCR-I1.1-005-001` (A′); not counted as pass |

## 10. Overall verdict

**`PASS`** for the QA-owned gates (`G-AUTO`, `G-INT`) at `a572853fff0386807d83e23357908effd1a1f701`, **with 4 findings (2 × Medium, 2 × Low)** and **TC-035 coverage rated PARTIAL** (failure-invariance and populated-DB recovery unproven).

This is **not** a task-completion PASS: `G-CLIENT` remains **DEFERRED**, and task `completed` must stay conditional on the `TASK-I1.1-016` backfill on the 016 Head SHA. Findings F-001/F-002 should be routed to a Fix Implementer (and a new Head SHA would invalidate this report under TC-106).

---

### Evidence logs

Raw logs for every gate are in this directory (`raw-fmt.log`, `raw-clippy.log`, `raw-test.log`, `raw-04…raw-16*.log`, `raw-11/12-*-lf.log`, `raw-13-sha256sums-lf.log`, `raw-cold-build.log`, `raw-pr-checks.log`, `raw-ci-run.json`, `raw-pr-view.json`, `raw-pnpm-install.log`).

### Known limitations

- The real-client gate was not run (approved deferral); its scenarios are not covered here.
- The main worktree is CRLF by `core.autocrlf=true`; gates 11/12/13 require LF and were run in the throwaway LF worktree, which is removed after this report.
- `pnpm install --frozen-lockfile` was required locally for gate 5 (CI runs it in the `front-end workspace` job); `node_modules` is untracked and the worktree remains clean.
- Cold build proves target-dir cold, not registry cold (Cargo registry cache was warm); the exact pinned closure was still resolved from `Cargo.lock` and compiled from scratch.
