# QA2 Report — TASK-I1.1-005 (independent QA Verifier, round 2)

| Field | Value |
|---|---|
| `qa_id` | `QA2-I1.1-005-20261208T170855Z` |
| `tested_head_sha` | `038630f1d43b5e073e2c4130be30b3f1769041ee` |
| PR | [#70](https://github.com/xueshuaihui/Maestro/pull/70) — `feat(i1.1-005): SQLite connection, migration runner and backup store` |
| Base | `main` @ `4f71f575547d52c3556e8cc2eca28f527d1d92ff` |
| Worktree | `C:/Users/xuesh/.maestro/worktrees/w-qa-005` (detached @ SHA, `git status` clean) |
| Round | 2 (independent session; round 1 tested `a572853`) |
| Role | Independent QA Verifier (`docs/templates/roles/qa-verifier.md`) |
| Date (UTC) | 2026-12-08T17:08:55Z |
| Host | Windows 10.0.26200 x86_64; `rustc`/`cargo` 1.100.1; `x86_64-pc-windows-gnu`; MinGW `cc` from `C:/msys64/mingw64/bin` |
| Python | 3.12.14 (PyYAML, jsonschema) |

Gates owned by QA: **`G-AUTO`** (`automated_unit_lint_typecheck`) and **`G-INT`** (`integration_contract_regression`).
`G-CLIENT` is **not mine** and is **DEFERRED** by `PCR-I1.1-005-001` (A′) to `TASK-I1.1-016`; it is not executed, not judged, and not counted as a pass anywhere below.

> **Independence.** Every command below was run in round 2 from the clean worktree at the exact SHA; no round-1 log, exit code or test count is reused. The fix diff (`git diff a572853...038630f`) was read only to locate the changes being adjudicated.

---

## 1. Command matrix (command | cwd | exit | verdict | tail)

All cargo commands ran with cwd `src-tauri` (the workspace manifest lives there). Python gates ran at the repo root (`w-qa-005`) unless marked LF. The LF worktree was a throwaway `git -c core.autocrlf=false worktree add --detach … 038630f` checkout, removed after use.

| # | Command | cwd | exit | verdict | tail |
|---|---|---|---|---|---|
| 1 | `cargo fmt --all --check` | `src-tauri` | **0** | **PASS** | (no output) |
| 2 | `cargo clippy --workspace --all-targets -- -D warnings` | `src-tauri` | **0** | **PASS** | `Finished dev profile … in 0.92s`, no warnings |
| 3 | `cargo test --workspace` | `src-tauri` | **0** | **PASS** | 81 passed / 0 failed / 0 ignored (details §1.1) |
| 4 | `python3 tests/test_schema_invariants.py` | repo root | **0** | **PASS** | `foreign_key_check []` / `ALL INVARIANT TESTS PASSED` |
| 5 | `python3 scripts/check_licenses.py` | repo root | **0** | **PASS** | `check_licenses: PASS (Rust: 7 local members, 21 pinned third-party; node: …)` |
| 6 | `python3 scripts/lint_sql.py` | repo root | **0** | **PASS** | `lint_sql: PASS (6 file(s))` |
| 7 | `python3 tests/test_document_contracts.py` | repo root | **0** | **PASS** | `commands=139 events=60 schema_defs=232 tasks=132 cards=132 requirements=91 tests=108 pages=30` |
| 8 | `python3 tests/test_doc_encoding.py` | repo root | **0** | **PASS** | `PASS UTF-8 strict decode: 2245 files … skipped 208 binary payload(s)` |
| 9 | `python3 tests/test_task_readiness.py` | repo root | **0** | **PASS** | `total=132 spec_ready=132 lifecycle_ready=12 lifecycle_claimed=1 lifecycle_completed=13 in_refinement=106` |
| 10 | `python3 tests/test_client_validation_contracts.py` | repo root | **0** | **PASS** | `tasks=132, acceptance_criteria=373, scenarios=373, verification_methods=6, iterations=11, sessions=10` |
| 11-LF | `python3 scripts/ci_plan_sync.py` | LF worktree | **0** | **PASS (authoritative)** | `PASS (17 steps mirror ci.yml, cargo.lock digest current)` |
| 12-LF | `python3 tests/test_ci_plan_sync_guard.py` | LF worktree | **0** | **PASS (authoritative)** | `PASS ci plan sync guard: … all rejected` |
| 11-CRLF | `python3 scripts/ci_plan_sync.py` | repo root (CRLF) | 1 | **CRLF ARTIFACT, not authoritative** | `cargo-lock.sha256 is stale: recorded=099d7fe1… actual=c5e3f85c…` |
| 12-CRLF | `python3 tests/test_ci_plan_sync_guard.py` | repo root (CRLF) | 1 | **CRLF ARTIFACT (cascade of #11)** | `test_cli_documented_check_flag_is_accepted` expects 0 |
| 13 | `cd docs && sha256sum -c SHA256SUMS.txt` | LF worktree `docs` | **0** | **PASS** | **261 OK, 0 FAILED** (§6) |
| 14 | `gh pr checks 70` | repo root | **0** | **PASS** | 6/6 jobs `pass`, run `48113187715` (§7) |
| 15 | `cargo build --workspace --offline --locked` | `src-tauri`, fresh `CARGO_TARGET_DIR` | **0** | **PASS** | `Finished dev profile … in 15.99s` (§5) |
| 16 | `cargo test -p maestro-infrastructure --lib <10 named tests> -- --exact` | `src-tauri` | **0** each | **PASS** | 10/10 individual runs (§4) |
| 17 | mutation probes (isolated scratch checkout) | scratch | 101/0 as designed | **PASS (adjudication)** | §3 |
| 18 | TC-109 on-disk plan validation (`jsonschema` Draft 2020-12) | LF worktree | **0** | **PASS** | 0 schema errors, 6 methods, G-CLIENT `required`, G-E2E `not_applicable` + reason |
| — | `CLIENT-TASK-I1.1-005-01/-02` | — | — | **NOT_RUN / DEFERRED** | approved A′ to `TASK-I1.1-016`; not QA's gate, not counted |

The CRLF failure of #11/#12 is **not a code result**: `src-tauri/Cargo.lock` bytes are CRLF in this checkout (`core.autocrlf=true`), and `scripts/ci_plan_sync.py` hashes raw bytes. Measured directly:

```
raw CRLF sha256      = c5e3f85cc1c4aa3ac4ea6a6d9cfe12088754472fe9e2123bfa24feae014df601
CRLF→LF sha256       = 099d7fe1d42480d433881e274d6b037e80143249f941b7a41690a91695204d3b
recorded digest      = 099d7fe1d42480d433881e274d6b037e80143249f941b7a41690a91695204d3b   ✅
LF worktree lock CRLF? = False
```

The LF worktree is the faithful equivalent of CI's ubuntu checkout; those results are authoritative.

### 1.1 Test totals and delta vs round 1

| Target | round 2 passed | round 1 passed (a572853) | delta |
|---|---:|---:|---:|
| `maestro-adapters` | 14 | 14 | 0 |
| `maestro-application` | 4 | 4 | 0 |
| `maestro-daemon` | 3 | 3 | 0 |
| `maestro-domain` | 5 | 5 | 0 |
| `maestro-infrastructure` | **50** | 43 | **+7** |
| `maestro-ipc` | 3 | 3 | 0 |
| `maestro-ports` | 2 | 2 | 0 |
| doc-tests (7 targets) | 0 | 0 | 0 |
| **Total** | **81** | **74** | **+7** |

`0 failed`, `0 ignored` in round 2. The +7 is exactly: 1 renamed/strengthened fresh-DB test (net 0) + 7 genuinely new tests (`a_failing_upgrade_restores_the_pre_migration_snapshot`, `a_failing_self_transacting_migration_is_rolled_back`, `migration_bodies_cannot_override_foreign_key_off`, `reset_to_empty_removes_every_user_object`, `open_refuses_a_marked_database_until_the_escape_hatch_clears_it`, `a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot`, `a_stale_snapshot_sidecar_is_ignored_and_removed`). `--list` enumerates 81 tests.

**Flakiness check (not required by round 1):** the full suite was run three times — default threads twice, and `cargo test --workspace -- --test-threads=1` once. All three: **81 passed / 0 failed** (exit 0). Infrastructure took 1.40 s, 1.43 s, 3.05 s respectively. No test depends on scheduling or on another test's temp directory.

---

## 2. Round-1 finding adjudication (independent)

### F-001 — **CLOSED** (failure-injection test is no longer tautological; Windows fresh-DB invariant is asserted)

Renamed/rewritten test `sqlite::migrations::tests::a_failing_migration_leaves_the_fresh_database_empty_and_unstartable` (`migrations.rs:1174-1228`). The old `err.message().contains("recovery:")` substring (emitted unconditionally) is gone. The body now asserts the post-condition the plan froze:

```rust
assert!(
    err.message().contains("empty pre-migration state"),
    "the fresh database must be restored to its pre-migration state, got: {}",
    err.message()
);
assert_eq!(db.schema_version().expect("version"), None);
assert!(db.table_names().expect("tables").is_empty());
assert!(!db.has_user_tables().expect("tables"));
assert!(db.is_marked_unstartable());
let marker = std::fs::read_to_string(db.unstartable_marker()).expect("marker");
assert!(marker.contains("DB_MIGRATION_FAILED"));

let refusal = Db::open(&config).expect_err("marked database must not start");
assert_eq!(refusal.code(), DbErrorCode::Unstartable);
let reopened = Db::open_for_restore(&config).expect("escape hatch");
reopened.clear_unstartable().expect("clear");
let clean = Db::open(&config).expect("a cleared database opens normally");
assert_eq!(clean.schema_version().expect("version"), None);
assert!(clean.table_names().expect("tables").is_empty());
```

`recover(None)` now calls `Db::reset_to_empty()` (drop every user object through the live connection) instead of `std::fs::remove_file`, which is the part that could not work on Windows.

**Would it fail if the bug were reintroduced? Yes — proven by mutation.** In an isolated scratch checkout at the same SHA I reverted `recover(None)` to the old `std::fs::remove_file` body and ran this exact reviewed test:

```
test result: FAILED. 0 passed; 1 failed
... observed message: "… recovery: could not discard fresh database:
另一个程序正在使用此文件，进程无法访问。 (os error 32); marker: written"
```

Windows returns `ERROR_SHARING_VIOLATION` (os error 32) because the bundled SQLite VFS opens without `FILE_SHARE_DELETE`; the message no longer contains `empty pre-migration state`, and the half schema would also fail the `schema_version == None` / `table_names().is_empty()` assertions. The test therefore detects both the recovery-message regression and the state regression.

### F-002 — **CLOSED** (populated-DB failed-upgrade restore-from-backup now exists and exercises `recover(Some(backup))`)

New test `sqlite::migrations::tests::a_failing_upgrade_restores_the_pre_migration_snapshot` (`migrations.rs:1230-1285`) loads the real `tests/fixtures/schema_v1_3.sql`, copies the real `0001/0002/0003`, writes a broken `0004`, then:

```rust
let version_before = db.schema_version().expect("version");
let tables_before = db.table_names().expect("tables");
let err = MigrationRunner::new(&db, migrations)
    .with_backups(store.clone())
    .migrate(Some("1.4.0"))
    .expect_err("the injected failure must abort the upgrade");
assert_eq!(err.code(), DbErrorCode::MigrationFailed);
assert!(err.message().contains("restored snapshot"), …);
assert!(err.message().contains("cleared the marker"), …);
assert_eq!(db.schema_version().expect("version"), version_before);
assert_eq!(db.table_names().expect("tables"), tables_before);
assert!(!db.is_marked_unstartable());
Db::open(&DbConfig::new(db.path())).expect("restored database opens");
```

Because the database is non-empty, `pre_migration_backup = Some(store.create(db))`; the failure path is `mark_unstartable` → `recover(Some(record))` → `store.restore(db, &record.id, record.metadata.schema_version)`. `store.restore` is reached and its success branch is the only branch that produces `"restored snapshot … and cleared the marker"`.

**Would it fail if the bug were reintroduced? Yes for a broken recovery — proven by mutation.** Isolated scratch mutation replacing the `recover(Some)` restore with `None` (no restore):

```
test result: FAILED. 0 passed; 1 failed
panicked: a populated database must be restored from its pre-migration snapshot,
got: apply migration 0004_v1_3_to_v1_4.sql: near ";" …
```

**Nuance (new finding F-005, Low).** A *silent no-op* restore that still returns `Ok(())` is **not** caught: mutation `f002b` (`store.restore` replaced by `Ok(())`) makes the reviewed test **pass**. The reason is that the injected `0004` is a syntax error inside the runner-owned transaction, so it rolls back before recovery and the pre/post version+table assertions hold regardless. The test proves the recovery branch runs and reports success, not that the restore bytes are load-bearing. The restore primitive is independently proven by `restore_brings_back_a_deleted_row` and `upgrading_a_populated_database_snapshots_it_first` (which really restores and re-reads the version), so the composite risk is Low — see F-005 for the concrete improvement.

### F-004 — **OPEN (accepted residual, Low)** — unknown-schema-version path still writes no unstartable marker

The fix round did **not** change this path. `an_unknown_schema_version_is_not_guessed_at` (`migrations.rs:1120-1138`) still asserts only the error code:

```rust
let err = runner(&db, &store)
    .migrate(Some("1.4.0"))
    .expect_err("must not guess");
assert_eq!(err.code(), DbErrorCode::PostCheckFailed);
// no marker assertion, no state assertion
```

In `migrate`, when nothing is pending the code returns from the `pending.is_empty()` branch via `check_expected_version(...)` **before** the `mark_unstartable` logic. Independent probe: I added `assert!(db.is_marked_unstartable())` to a scratch copy of that test and ran it:

```
test result: FAILED. 0 passed; 1 failed
panicked: F-004 probe: expected an unstartable marker
```

So **the reviewed test would not fail if the "bug" (no marker) were reintroduced — it is still present.** Mitigation/why it is Low: nothing is mutated before the early return (the DB stays exactly at the unknown version), and every `migrate(Some(expected))` call fails closed; the fix log records this as `ACCEPTED-RESIDUAL` with the rationale that marking a possibly-downgradable database unstartable would be stronger than the evidence justifies. I accept that rationale as non-blocking, but the finding is **not closed**, and the test’s name over-claims what it asserts. One further residual worth recording: with `migrate(None)` on an unknown-version DB, `check_expected_version` is a no-op and the run returns `Ok` (silent no-op); safety currently depends on the caller passing the expected version (016 does). Severity stays **Low**; it is not a gate failure.

No **DEFECT** is confirmed at product level by any failing gate. F-001/F-002 are closed; F-004 is an open, documented Low residual.

---

## 3. Mutation probes (isolated scratch checkout, same SHA)

Baseline (unmutated) runs of the three reviewed tests all passed. Each mutation was applied to a scratch `git worktree` at `038630f`, tested, then reverted; the worktree was removed. The repository worktree was never modified.

| Probe | Mutation | Expected | Observed |
|---|---|---|---|
| baseline f001/f002/f004 | none | 3 × pass | 3/3 exit 0 |
| `f001` | `recover(None)` reverted to old `remove_file` | test must fail | **FAIL (exit 101)** — os error 32, no "empty pre-migration state" |
| `f002` | `recover(Some)` returns `None` (no restore) | test must fail | **FAIL (exit 101)** — no "restored snapshot" |
| `f002b` | `recover(Some)` returns fake `Ok(())` without restoring | test should fail if load-bearing | **PASS (exit 0)** → test not load-bearing; F-005 |
| `f004` | added `assert!(db.is_marked_unstartable())` to the unknown-version test | fails if no marker (current state) | **FAIL (exit 101)** → F-004 confirmed still open |

---

## 4. New-behaviour tests (explicit runs)

Each was run alone with `cargo test -p maestro-infrastructure --lib <name> -- --exact --nocapture`, cwd `src-tauri`:

| Behaviour | Test | Result |
|---|---|---|
| fresh-DB failure reset | `sqlite::migrations::tests::a_failing_migration_leaves_the_fresh_database_empty_and_unstartable` | **PASS** (exit 0) |
| reset primitive | `sqlite::connection::tests::reset_to_empty_removes_every_user_object` | **PASS** |
| marker enforcement + escape hatch | `sqlite::connection::tests::open_refuses_a_marked_database_until_the_escape_hatch_clears_it` | **PASS** |
| self-transacting rollback | `sqlite::migrations::tests::a_failing_self_transacting_migration_is_rolled_back` | **PASS** |
| restore post-check rollback | `sqlite::backup::tests::a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot` | **PASS** |
| FK override protection | `sqlite::migrations::tests::migration_bodies_cannot_override_foreign_key_off` | **PASS** |
| stale sidecar cleanup | `sqlite::backup::tests::a_stale_snapshot_sidecar_is_ignored_and_removed` | **PASS** |
| restore sidecar assertions | `sqlite::backup::tests::restore_brings_back_a_deleted_row` | **PASS** |
| populated recovery (F-002) | `sqlite::migrations::tests::a_failing_upgrade_restores_the_pre_migration_snapshot` | **PASS** |
| rejected-run freshness | `sqlite::migrations::tests::a_wrong_expected_version_fails_the_post_check` | **PASS** |

**Flakiness:** none observed. All of these also passed inside the two default full-suite runs and the single-threaded full-suite run. They each use their own `TempDir` (removed on drop) and a real on-disk SQLite file; no shared path or ordering dependency.

---

## 5. Cold-build independence and lock inventory

```
COLD_TARGET = C:\Users\xuesh\.maestro\scratch\i1.1-005-verify\qa2\cold-target   (created empty, after Remove-Item)
cwd         = w-qa-005\src-tauri
command     = cargo build --workspace --offline --locked
CARGO_TARGET_DIR = $COLD_TARGET
exit        = 0
result      = Finished `dev` profile [unoptimized + debuginfo] target(s) in 15.99s
```

Compiled from zero: all 7 workspace crates plus the third-party closure (`version_check, shlex, find-msvc-tools, typenum, pkg-config, vcpkg, fallible-streaming-iterator, fallible-iterator, bitflags, cpufeatures, smallvec, cfg-if, generic-array, cc, libsqlite3-sys, block-buffer, crypto-common, digest, sha2, rusqlite`). `--offline --locked` means no registry/network resolution and an unchanged lock.

Lock inventory, parsed independently:

```
[[package]] blocks = 28
third-party (source=) = 21
local members         = 7   {maestro-domain, maestro-ports, maestro-application,
                             maestro-infrastructure, maestro-ipc, maestro-adapters, maestro-daemon}
```

`git diff a572853 038630f -- src-tauri/Cargo.lock` is **empty**: the fix round added **no crate** and changed no version. `libc@0.2.191` is in the 21-entry inventory but is not compiled on Windows (`unix` cfg), so 20 third-party crates compile here — expected, not missing. The 21 names/versions match `scripts/check_licenses.py::PINNED_RUST_DEPENDENCIES` name-for-name (gate #5 exit 0).

---

## 6. Licence-guard negative probes (scratch copy only)

A **copy** of `scripts/check_licenses.py` was run against **copies** of `src-tauri/Cargo.lock` in `…/qa2/probes/`; the repository copy and the real lock were never touched. The node side used a synthetic minimal fixture (one `package.json` per declared dependency, all MIT) so the probe isolates the Rust inventory guard.

| Probe | Mutation | Expected | Actual | Diagnostic |
|---|---|---|---|---|
| control | unmodified lock | 0 | **0** | `PASS (Rust: 7 local members, 21 pinned third-party; …)` |
| a | add `sha2@0.10.8` beside pinned `sha2@0.10.9` | 1 | **1** | `unpinned third-party crate: sha2@0.10.8` + `resolves sha2 to multiple versions ['0.10.8','0.10.9']` |
| b | `rusqlite@0.43.0` source changed to `git+https://…` | 1 | **1** | `third-party crate rusqlite@0.43.0 comes from 'git+…'; only 'registry+https://github.com/rust-lang/crates.io-index' is pinned` |
| c | remove the pinned `version_check@0.9.5` block | 1 | **1** | `pinned crate version_check@0.9.5 is gone from Cargo.lock` |

**4/4 as expected.** This independently confirms the security-relevant fix: a duplicate version, a re-source at the same name@version, and a removal all fail closed; the control passes.

---

## 7. Manifest gate (LF worktree)

```
cwd     = <LF worktree>/docs   (detached @ 038630f, core.autocrlf=false, lock CRLF = False)
command = sha256sum -c SHA256SUMS.txt
exit    = 0
result  = 261 OK, 0 FAILED
```

Cross-check (`manifest_check.py`, QA-owned, UTF-8):

```
SHA256SUMS lines      = 261
FILE_INDEX File count = 261
FILE_INDEX path lines = 261
counts all equal      = True
path sets identical   = True
```

10 hashes spot-checked against `git cat-file blob HEAD:docs/<path>` (not the checked-out bytes): **10/10 OK**. The throwaway LF worktree was removed afterwards; the CRLF main worktree was never re-lined.

---

## 8. CI evidence

- PR #70 `headRefOid = 038630f1d43b5e073e2c4130be30b3f1769041ee` (**exact match**), `baseRefName = main`, `mergeStateStatus = CLEAN`, `state = OPEN`.
- Run **`48113187715`** (`workflowName = ci`, `event = pull_request`): `headSha = 038630f1d43b5e073e2c4130be30b3f1769041ee`, `status = completed`, `conclusion = success`, `createdAt = 2026-12-08T17:01:31Z`, URL `https://github.com/xueshuaihui/Maestro/actions/runs/48113187715`.
- `gh pr checks 70` → all six jobs `pass`:

| Job | Conclusion |
|---|---|
| `toolchain pin` | **pass** |
| `rust workspace` | **pass** |
| `front-end workspace` | **pass** |
| `sql assets` | **pass** |
| `yaml and json contracts` | **pass** |
| `documentation guards` | **pass** |

The run’s `headSha` is the tested SHA, so the CI evidence is bound to this exact commit.

---

## 9. TC coverage re-judgement

### TC-035 — Migration Upgrade — **COVERED for success + real failure/conflict + recovery (task level)**

| Role | Concrete tests (all `cargo test --workspace`, all passing) |
|---|---|
| Success | `a_fresh_database_skips_the_v1_1_data_upgrade`; `the_migrated_schema_matches_the_contract_snapshot`; `a_v1_1_database_runs_the_data_upgrade_and_skips_the_bootstrap`; `upgrading_a_populated_database_snapshots_it_first`; `a_second_run_reruns_nothing` |
| Real failure / conflict | `a_failing_migration_leaves_the_fresh_database_empty_and_unstartable` (fresh); `a_failing_upgrade_restores_the_pre_migration_snapshot` (populated); `a_wrong_expected_version_fails_the_post_check`; `an_unknown_schema_version_is_not_guessed_at`; `editing_an_applied_migration_is_rejected`; `a_migration_without_a_backup_store_is_refused_once_data_exists`; `a_renamed_migration_is_rejected_rather_than_skipped`; `an_undeclared_migration_is_rejected_rather_than_guessed`; `migration_bodies_cannot_override_foreign_key_off`; `a_failing_self_transacting_migration_is_rolled_back` |
| Boundary (version matrix) | empty → 1.2.0 → 1.3.0 → 1.4.0 with 0002 waived; V1.1.0 → 1.2.0 → … with 0001 waived; V1.3.0 → 1.4.0 |
| Recovery | `restore_brings_back_a_deleted_row`; `a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot`; populated failed-upgrade restore (above); backup negatives `snapshot_ids_are_never_overwritten`, `a_tampered_snapshot_is_rejected_before_it_is_used`, `a_stale_snapshot_sidecar_is_ignored_and_removed` |

**Plain answer: yes — TC-035’s success path and a real failure/conflict path (plus boundary and recovery) are now fully covered at the migration-runner level this task owns.** The two round-1 gaps (F-001, F-002) are closed and mutation-verified. The only caveat is scope, not a gate: the repo-wide TC-035 definition also names V1.1→V1.2 **data backfill/provenance**; the Rust `schema_v1_1.sql` fixture is schema-only (0 `INSERT`s), so the runner test executes 0002’s backfill statements over empty tables. The repository’s `tests/test_migration_v1_1_to_v1_2.py` seeds representative rows but is not wired into CI or this matrix. Data-content assertions belong to the migration-authoring/integration tasks (001 / I1.3-013), not the 005 runner; recorded as a known limitation rather than a 005 defect.

### TC-105 — per-task real-client operation — **DEFERRED (approved A′), NOT_RUN**

- No automated test maps to it by design; `G-CLIENT` scenarios `CLIENT-TASK-I1.1-005-01/-02` were **not executed and not judged** by me.
- Authority: `PCR-I1.1-005-001` (`APPROVED`/`APPLIED`), A′ moves the gate to `TASK-I1.1-016`; evidence must read `gate_status=deferred_to_task_i1.1-016` + `backfill_head_sha`, never `PASS`.
- Verdict: **DEFERRED / NOT_TESTED**, correctly excluded from the QA verdict.

### TC-106 — fix → full re-verification loop — **PROCESS GATE, no unit test**

- No automated test can represent it. It is the obligation that any failure produces a Finding → Fix → **new Head SHA** → full matrix rerun.
- This round **is** that rerun for `038630f` (the round-1 Head was `a572853`; the fix produced a new SHA). All evidence above is bound to `038630f`; no result was reused.
- Honest status: **satisfied for this SHA by construction of this matrix**; not independently testable as a unit test. Any further fix invalidates this report.

### TC-109 — Task Execution Plan V2 matrix — **COVERED for this plan; on-disk guard gap remains (F-003 accepted residual)**

Independent validation of the real `docs/iterations/i1.1/TASK-I1.1-005/TASK-EXECUTION-PLAN.yaml` with `jsonschema` Draft 2020-12:

```
schema_errors = 0
schema_version = 2
gate_methods  = [automated_unit_lint_typecheck, code_review, e2e_os_host,
                 integration_contract_regression, real_client_operation,
                 security_performance_accessibility] (6, exactly)
G-CLIENT = required | required_role: client_operation_verifier
G-E2E    = not_applicable | non_applicability_reason: True
client_validation.required = True
scenarios = [CLIENT-TASK-I1.1-005-01, CLIENT-TASK-I1.1-005-02]
```

This plan conforms. The known residual (round-1 **F-003**, accepted, not fixed) remains: CI’s `test_client_validation_contracts.py` validates only an inline synthesised plan, not the on-disk plans, so this conformance check is manual QA evidence, not a repo-wide guard.

---

## 10. Scope invariants (A′ discipline)

```
git diff origin/main -- docs/tasks/tasks.yaml                   → empty  ✅
git diff --stat origin/main..038630f -- src src-tauri/desktop contracts → empty  ✅
git status --porcelain (w-qa-005 @ 038630f)                    → clean (0 lines)  ✅
HEAD = 038630f1d43b5e073e2c4130be30b3f1769041ee                 ✅
```

`origin/main` resolves to `4f71f57` (the stated base). The change set is confined to `docs/`, `scripts/check_licenses.py`, and `src-tauri/{Cargo.toml,Cargo.lock,crates/maestro-infrastructure/**}` — no IPC/contract, desktop or front-end changes.

---

## 11. Findings

| id | Severity | Status | Summary |
|---|---|---|---|
| F-001 | Medium (round 1) | **CLOSED** | Fresh-DB failure test now asserts empty schema + marker + refused start + escape hatch; mutation reverting to `remove_file` fails on Windows (os error 32). |
| F-002 | Medium (round 1) | **CLOSED** | Populated V1.3 → 1.4 failed upgrade now has a test that reaches `recover(Some(backup))`, restores, clears the marker and asserts pre/post version+table equality; mutation removing the restore fails it. |
| F-003 | Low (round 1) | **OPEN — accepted residual** | TC-109 has no automated guard over on-disk plan files; QA manually validated the 005 plan (0 errors). Pre-existing, not introduced by 005. |
| F-004 | Low (round 1) | **OPEN — accepted residual** | Unknown-schema-version early return still writes no unstartable marker; the test asserts only the error code. No mutation occurs before the early return, API fails closed on every `migrate(Some(expected))`; `migrate(None)` would be a silent no-op. |
| **F-005** | **Low (new, QA2)** | **OPEN — non-blocking** | The populated-recovery test is not load-bearing for a **material** restore: a silent no-op restore returning `Ok(())` still passes it (mutation `f002b`), because the injected `0004` syntax error is rolled back by the runner before recovery, so the version/table assertions hold regardless. Suggested (not applied): make the injected failure commit damage before failing (e.g. a self-transacting migration that `DROP`s then errors), or assert the `RestoreOutcome`/safety-snapshot evidence. Restore itself is independently tested, so risk is Low. |

No Medium/High/Blocker finding remains open. No failing gate produced evidence of a product defect.

---

## 12. Gate verdicts and overall verdict

| Gate | Verdict |
|---|---|
| `G-AUTO` — automated_unit_lint_typecheck | **PASS** (fmt, clippy `-D warnings`, 81/81 tests, 7 Python guards) |
| `G-INT` — integration_contract_regression | **PASS** (LF cargo-lock digest, ci-plan sync + guard, 261/261 docs manifest, cold offline build, migrations/terminal version 1.4.0, CI green on exact SHA) |
| `G-CLIENT` — real_client_operation | **NOT_RUN — DEFERRED** to `TASK-I1.1-016` by `PCR-I1.1-005-001` (A′); not counted as pass |

### Overall verdict: **`PASS`** for the QA-owned gates (`G-AUTO`, `G-INT`) at `038630f1d43b5e073e2c4130be30b3f1769041ee`

- Round-1 F-001 and F-002 are **CLOSED** and independently mutation-verified.
- F-004 remains **OPEN** as a Low, documented accepted residual (not a gate failure); F-003 and the new F-005 are Low/non-blocking.
- TC-035 is covered for success + real failure/conflict + boundary + recovery; TC-105 remains **DEFERRED**; TC-106 is satisfied by this full new-SHA rerun; TC-109 conforms for this plan, with the known on-disk guard gap.

This is **not** a task-completion PASS: `G-CLIENT` remains **DEFERRED**, and task `completed` must stay conditional on the `TASK-I1.1-016` backfill on the 016 Head SHA.

---

### Evidence logs (all under `…/qa2/logs/`)

`01-fmt.log`, `02-clippy.log`, `03-test-default-1.log`, `03-test-default-2.log`, `03-test-single-thread.log`, `04-schema-invariants.log`, `05-check-licenses.log`, `06-lint-sql.log`, `07-document-contracts.log`, `08-doc-encoding.log`, `09-task-readiness.log`, `10-client-validation.log`, `11-ci-plan-sync-{lf,crlf}.log`, `12-ci-plan-sync-guard-{lf,crlf}.log`, `13-sha256sums-lf.log`, `13b-manifest-crosscheck.log`, `14-licence-probes.log`, `15-pr-checks.log`, `15-pr-view.json`, `15-ci-run.json`, `15-ci-jobs.json`, `16-base-f00{1,2,4}.log`, `16-mut-f001.log`, `16-mut-f002.log`, `16-mut-f002b-fake-success.log`, `16-mut-f004.log`, `17-newtest-*.log`, `17-test-list.log`, `18-tc109-plan-validation.log`. Probe/mutation/validation drivers: `probe_licence.py`, `apply_mutation.py`, `manifest_check.py`, `validate_plan.py`; probe report `probes/report.txt`. Machine summary: `summary2.json`.

### Known limitations

- The real-client gate was **not run** (approved deferral); its scenarios are not covered or judged here.
- The main worktree is CRLF by `core.autocrlf=true`; gates #11/#12/#13 require LF and were run in a throwaway LF worktree (the CRLF exit-1 results are byte artifacts, explained in §1). The LF worktree was removed after the run.
- Cold build proves target-dir cold, not registry cold (the Cargo registry cache was warm); `--offline --locked` still proves the exact pinned closure resolved from `Cargo.lock` and compiled from zero.
- TC-035’s V1.1→V1.2 data-backfill content is not asserted by the Rust suite (schema-only fixture); it is exercised only by the unwired `tests/test_migration_v1_1_to_v1_2.py` and belongs to the migration-authoring/integration tasks.
- `migrate(None)` on an unknown-version database returns `Ok` (no pending work, nothing to compare); the fail-closed property depends on callers passing the expected version, as 016 does. Recorded under F-004.
