# REVIEW-CR2-I1.1-005 — Independent Code Review, round 2

| Field | Value |
|---|---|
| review_id | `CR2-I1.1-005-20261208T171146Z` |
| reviewed_head_sha | `038630f1d43b5e073e2c4130be30b3f1769041ee` |
| previous_head_sha (round 1) | `a572853fff0386807d83e23357908effd1a1f701` |
| base_sha | `4f71f575547d52c3556e8cc2eca28f527d1d92ff` (`main`, = merge-base) |
| task_id | `TASK-I1.1-005` |
| pr | https://github.com/xueshuaihui/Maestro/pull/70 |
| role | Independent Code Reviewer (round 2; not the author, not round-1 reviewer) |
| worktree | `C:/Users/xuesh/.maestro/worktrees/maestro-impl-005` (HEAD == reviewed SHA, clean before/after) |
| scratch | `C:/Users/xuesh/.maestro/scratch/i1.1-005-verify/cr2/` (all builds/mutations there; `git status --porcelain` empty) |
| review_time_utc | `2026-12-08T17:11:46Z` |
| **decision** | **APPROVE** |

## 1. Summary

The fix commit turns the Windows fresh-DB discard from an impossible `unlink` of an open file into an
in-place `reset_to_empty` through the live connection, enforces the unstartable marker on open,
matches the approved foreign-key order, makes the licence guard fail closed on duplicate versions and
non-registry sources, and rolls a failed restore back to its safety snapshot. I re-ran the gates
myself (`cargo test --workspace` = **81 passed**, `maestro-infrastructure` = **50**, fmt/clippy clean,
all Python guards exit 0) and ran a **mutation harness** against a scratch copy to test whether the
new tests can actually see regressions.

**Every round-1 BLOCKER/MAJOR is functionally closed.** Five MINOR and six NIT observations remain;
none is a product defect and none is a blocker. Three of them are genuine *test-strength* gaps
(M-3, M-6, M-8 below): a test that names a recovery mechanism still passes when that mechanism is
stubbed out, because the pre- and post-states it compares happen to be identical. The production
code for those mechanisms is correct (verified by reading and by the other restore tests), so I do
not block this SHA on them, but they should be tightened before the deferred `G-CLIENT` backfill at
TASK-I1.1-016, where the populated-DB upgrade path is actually exercised.

## 2. Adjudication of round-1 findings

Round-1 items: `CR-005-001..013`, `SEC-01..04`, QA `F-001`/`F-002` (the two Mediums named in the round-2 brief).
Counts: **17 CLOSED, 1 PARTIALLY_CLOSED, 1 OPEN (accepted NIT)**.

| id | round-1 severity | verdict | evidence (file:line at `038630f`) |
|---|---|---|---|
| CR-005-001 | BLOCKER | **CLOSED** | `src-tauri/crates/maestro-infrastructure/src/sqlite/connection.rs:330-407` (`reset_to_empty` reaches the state through the open connection; no `remove_file`), `.../migrations.rs:698-709` (`recover(None)`); test `.../migrations.rs:1174-1228`; reverted-bug mutation M-2 fails the test at `migrations.rs:1209` (`left: Some("1.2.0")`) |
| CR-005-002 | MAJOR | **CLOSED** | `connection.rs:81-96` (`open` refuses marker with `DB_UNSTARTABLE`), `:77-79` (`open_for_restore`), `:300-313` (`clear_unstartable` public, documented), `migrations.rs:373-384` (`migrate` refuses too); test `connection.rs:624-648`; mutation M-1 (enforcement removed) is caught |
| CR-005-003 | MAJOR | **CLOSED** | `migrations.rs:1174-1228` (fresh: empty + no version + marker + refused start + escape hatch), `:1231-1285` (populated: `recover(Some)`), `:1288-1326` (failing self-transacting rollback), `:1103-1117` (wrong-version now asserts empty DB). Residual test-strength: new **N-1** |
| CR-005-004 | MAJOR | **PARTIALLY_CLOSED** | `scripts/check_licenses.py:98-162`: multiset `Counter((name, version))` (`:127-139`), explicit multi-version rejection (`:141-150`), crates.io source pin (`:152-160`); independently reproduced 8/8 expected outcomes (duplicate lower version, identical duplicate block, git source, removal, drift, unpinned, member drift, control). Residual: the requested **automated** negative test is only a one-shot probe log — new **N-5** |
| CR-005-005 | MINOR | **CLOSED** | `migrations.rs:553-568` (wrapped rollback failure appended), `:591-613` (self-transacting rollback failure appended), doc corrected at `sqlite/mod.rs:101-108`; only documented best-effort cleanups remain `let _` |
| CR-005-006 | MINOR | **CLOSED** | `backup.rs:412-459` (post-check mismatch re-copies `pre_restore`, verifies version, else marks unstartable), `backup.rs:461` (marker cleared only after success); test `backup.rs:793-846`. Residual test-strength: new **N-2** |
| CR-005-007 | MINOR | **CLOSED** | `src-tauri/Cargo.toml:22` now cites `PCR-I1.1-005-002`; verified `docs/iterations/i1.1/TASK-I1.1-005/PCR-002-dependency-policy-d-k7-pinned.md` is the D-K7′ dependency PCR (PCR-001 is A′) |
| CR-005-008 | MINOR | **CLOSED** | `migrations.rs:491-519` (FK OFF for the whole migration period, check while OFF, ON only after), `:626-639` (invariant asserted, not trusted), `:750-767` (`without_foreign_key_pragmas` prevents bodies from flipping it); plan `TASK-EXECUTION-PLAN.yaml:32`; mutations M-4/M-5 caught. Residual doc/precision: **N-4** |
| CR-005-009 | MINOR | **CLOSED** | `migrations.rs:69-74` (doc now states the two real guarantees), `:918-925` (`loads_every_published_migration_in_order` asserts declared set == file set) |
| CR-005-010 | NIT | **CLOSED** | `src-tauri/crates/maestro-infrastructure/Cargo.toml:14-18` rewritten; no phantom dev-dependency |
| CR-005-011 | NIT | **OPEN (accepted)** | Nothing changed: `src-tauri/crates/maestro-infrastructure/src/lib.rs:12-15` and `TASK-EXECUTION-PLAN.yaml:33` still say the loader hash is compared with a registered value; for a first apply there is still no independent repository-side registered value. Acceptable per round 1; non-blocking |
| CR-005-012 | NIT | **CLOSED** | `backup.rs:279-282`, `:404-409`, `:504-510` (`remove_snapshot_sidecars` before/after restore and after snapshot create); tests `backup.rs:759-791` and sidecar assertions in `:716-756` |
| CR-005-013 | NIT | **CLOSED** | `docs/iterations/i1.1/TASK-I1.1-005/evidence/verifier/CLIENT-VERIFY-I1.1-005-20261208T164820Z.md:4` (`gate_status: DEFERRED_TO_TASK-I1.1-016`), `evidence/FIX-LOG.md:53`; no `PASS` claimed anywhere |
| SEC-01 | MAJOR | **CLOSED** | `scripts/check_licenses.py:127-150`; probe: pinned `sha2@0.10.8` inserted before `0.10.9` → exit 1 with both the unpinned and multi-version diagnostics |
| SEC-02 | MINOR | **CLOSED** | `scripts/check_licenses.py:52,155-160`; probe: `rusqlite@0.43.0` re-sourced to `git+…` → exit 1 |
| SEC-03 | MAJOR | **CLOSED** | Same code as CR-005-001 (`connection.rs:330-407`, `migrations.rs:698-709`); mutation M-2 proves the old Windows failure is now caught |
| SEC-04 | MINOR | **CLOSED** | `connection.rs:84` (open), `:300` (public clear), `migrations.rs:373` (migrate), `backup.rs:461` (verified restore clears); mutation M-1 caught. Residual coverage: new **N-3** |
| QA F-001 | Medium | **CLOSED** | `migrations.rs:1207-1216` now asserts `schema_version()==None`, `table_names().is_empty()`, `!has_user_tables()` and the marker — observable state, not a substring; mutation M-2 confirms sensitivity. Residual message precision: **N-7** |
| QA F-002 | Medium | **CLOSED** | `migrations.rs:1231-1285` exercises `recover(Some(pre_migration_backup))` and asserts version/table set/marker/startable. Residual test-strength: **N-1** |

### 2.1 Notes on the four substantive adjudications

**CR-005-001 (BLOCKER) — closed by construction and by mutation.** `reset_to_empty` never unlinks
anything; it rolls back, sets `foreign_keys=OFF`, `DROP`s every user object through the live
connection, checkpoints the WAL and restores `foreign_keys=ON` (`connection.rs:330-407`). The
original failure mode cannot recur because there is no file-handle/sharing interaction. The test no
longer relies on the unconditional `"recovery:"` prefix; it asserts `schema_version() == None`,
`table_names().is_empty()`, `!has_user_tables()`, the marker, and a *refused* `Db::open`
(`migrations.rs:1207-1227`). I reintroduced the round-1 code (`match self.db.reset_to_empty()` →
`match std::fs::remove_file(self.db.path())`) in a scratch copy and the test failed exactly at
`migrations.rs:1209` with `left: Some("1.2.0")` / `right: None` — i.e. the old Windows bug is now
visible to the suite. The invariant is therefore genuinely asserted, not tautological.

**CR-005-002 / SEC-04 — enforcement is real, and there is a documented way out.** `Db::open` checks
the marker before opening (`connection.rs:84-96`, message names both `BackupStore::restore` and
`Db::open_for_restore` + `clear_unstartable`). `MigrationRunner::migrate` refuses a handle that
became marked mid-process (`migrations.rs:373-384`). The escape hatch is genuinely reachable:
`open_for_restore` bypasses only the marker check (`connection.rs:77-79`), `clear_unstartable` is
public and documented (`:300-313`), and `BackupStore::restore` clears the marker after its
post-check (`backup.rs:461`). Mutation M-1 (removing the `Db::open` check) is caught by
`open_refuses_a_marked_database_until_the_escape_hatch_clears_it`. The permanent-wedge risk is gone;
an empty-but-marked database can be acknowledged by the operator. (Two of the new controls are not
covered by a failing test — see N-3 — but the code is a one-liner each and the underlying primitives
are tested.)

**CR-005-004 / SEC-01 / SEC-02 — fail closed, no remaining ordering/keying bug.** The guard keys the
inventory comparison by `(name, version)` as a multiset (`locked - pinned`, `pinned - locked`), and a
`versions_by_name` map rejects any crate resolved to more than one version. Source is checked
per entry against the exact crates.io string. No ordering dependency remains: tuple sorting only
affects diagnostic order. A duplicate block with the *same* name+version is also rejected (Counter
count 2 vs pinned 1). I independently drove the real `rust_packages()`/`main()` against a scratch
lock copy: control 0; duplicate lower version 1; identical duplicate block 1; git source 1; pinned
removal 1; version drift 1; unpinned add 1; local-member drift 1. The lock is unchanged by the fix
and still resolves to exactly the reviewed 21 crates. The only gap is that the negative cases are a
probe log, not a repo test (N-5).

**CR-005-008 — FK ordering now matches the plan, and a body override is caught.**
`apply_pending` sets `foreign_keys=OFF` in autocommit before any migration (`migrations.rs:496`),
`post_check` first asserts `PRAGMA foreign_keys == 0` and only then runs `PRAGMA foreign_key_check`
(`:626-647`), and `foreign_keys=ON` is restored only after the check (`:516-517`). Bodies can no
longer re-enable it because whole-line `PRAGMA foreign_keys …` statements are replaced with a
comment before execution (`:750-767`). The published chain is unaffected (0001's pragma was a no-op
inside its wrapper transaction; 0002/0003/0004 open with the pragma before their own `BEGIN`).
Mutations M-4 (drop the suppression) and M-5 (restore FK before the check) are both caught by
`migration_bodies_cannot_override_foreign_key_off`, which asserts `PostCheckFailed` and the
`foreign_key_check reported 1 violation` message.

## 3. Review of the fix commit itself (`git diff a572853...038630f`)

### 3.1 New/changed public surface

| item | visibility | assessment |
|---|---|---|
| `Db::open` marker gate | public behaviour | correct; message is actionable |
| `Db::open_for_restore` | `pub` | necessary seam for 016/operator; documented as the only bypass; not used by the runner |
| `Db::clear_unstartable` | `pub(crate)` → `pub` | justified (no snapshot exists for a discarded fresh DB, so an operator escape hatch is required); doc states the precondition |
| `Db::reset_to_empty` | `pub(crate)` | right visibility; recovery detail, not a caller API |
| `Db::mark_unstartable` | `pub(crate)` (unchanged) | right: only internal failure paths may write fail-closed state |
| `BackupStore::restore` clearing the marker | behaviour change | coherent with the documented recovery contract |

No accidental widening of `reset_to_empty`/`mark_unstartable`; nothing that should be `pub(crate)` is
`pub`. The new public docs are internally consistent except the broken intra-doc link in `Db::open`
(N-8).

### 3.2 New tests: mutation matrix

I extracted the tracked tree at this SHA into
`C:/Users/xuesh/.maestro/scratch/i1.1-005-verify/cr2/mut/`, applied one mutation at a time
(reverting to the pristine bytes afterwards), and ran the owning test with a separate scratch
`CARGO_TARGET_DIR`. Baseline in the copy: 50/50 pass.

| # | mutation | test run | result |
|---|---|---|---|
| M-1 | remove the marker check from `Db::open` | `open_refuses_a_marked_database_until_the_escape_hatch_clears_it` | **caught** (exit 101) |
| M-2 | revert `recover(None)` to `std::fs::remove_file(self.db.path())` (round-1 bug) | `a_failing_migration_leaves_the_fresh_database_empty_and_unstartable` | **caught** — `migrations.rs:1209`, `left: Some("1.2.0")`, `right: None` |
| M-3 | make the restore copy in `BackupStore::restore` a no-op (`Ok(())`) | `a_failing_upgrade_restores_the_pre_migration_snapshot` | **MISSED** — test still passes |
| M-4 | drop `without_foreign_key_pragmas` | `migration_bodies_cannot_override_foreign_key_off` | **caught** (gets `MigrationFailed`, not `PostCheckFailed`) |
| M-5 | run `post_check` after restoring `foreign_keys=ON` | `migration_bodies_cannot_override_foreign_key_off` | **caught** (new guard fires with a different message) |
| M-6 | remove `db.clear_unstartable()` from `restore` | `a_failing_upgrade_restores_the_pre_migration_snapshot` | **MISSED** — nothing exercises "restore alone clears the marker" |
| M-7 | remove the marked-DB refusal from `MigrationRunner::migrate` | all `sqlite::migrations` tests | **MISSED** — no test calls `migrate` on a marked handle |
| M-8 | make the safety-snapshot rollback in `restore` a no-op (keep the "rolled back" message) | `a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot` | **MISSED** — test still passes |
| M-9 | stop dropping `view` objects in `reset_to_empty` | `reset_to_empty_removes_every_user_object` | **MISSED** — test only asserts `table_names()`/version, not the views/triggers/indexes it seeds |

7 new test functions were added (`open_refuses_…`, `reset_to_empty_removes_every_user_object`,
`a_failing_upgrade_restores_…`, `a_failing_self_transacting_migration_is_rolled_back`,
`migration_bodies_cannot_override_foreign_key_off`, `a_stale_snapshot_sidecar_is_ignored_and_removed`,
`a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot`), plus 4 strengthened
existing tests (`a_failing_migration_…` renamed/strengthened, `a_wrong_expected_version_…`,
`a_fresh_database_…`, `restore_brings_back_a_deleted_row`). That matches the +7 count in the
`maestro-infrastructure` target (43 → 50). The **four caught** mutations (M-1/M-2/M-4/M-5) show the
tests for the BLOCKER, the marker gate and the FK controls are real; M-3/M-6/M-7/M-8/M-9 are the
test-strength findings below.

### 3.3 Fix-log claims vs. code (spot check)

The fix log's line references are accurate for the code paths I checked (`connection.rs:330`,
`:300`, `migrations.rs:373`, `:485-525`, `:618-640`, `:750`, `backup.rs:461`, `check_licenses.py:127-152`,
`Cargo.toml:22`). Two claims are overstated and are recorded as N-9/N-11: the populated-recovery test
does not assert "byte-for-byte" schema (it compares `schema_version` and `table_names`), and the
rollback/populated tests do not actually distinguish a real copy from a no-op (M-3/M-8). The fix log
is a claim record, so this does not change the code verdict.

## 4. New findings

No new BLOCKER or MAJOR. Five MINOR and six NIT.

### N-1 — MINOR — the populated-DB auto-restore test cannot distinguish a real restore from a no-op

`src-tauri/crates/maestro-infrastructure/src/sqlite/migrations.rs:1231-1285`. The injected `0004` is
`"-- injected failure\nCREATE TABLE broken (id INTEGER PRIMARY KEY;\n"` (`:1257-1260`) and carries no
`BEGIN`, so it runs in the runner's wrapper transaction and is rolled back; the database is
therefore already identical to the pre-migration state when `recover(Some)` runs. The state
assertions (`schema_version() == version_before`, `table_names() == tables_before`) are satisfied
even if `store.restore` copies nothing — mutation M-3 (restore copy replaced with `Ok(())`) leaves
the test green. Only a byte-identical pre/post state is compared. **Fix:** make the failure mutate
first (e.g. a self-transacting `0004` that commits a change and then fails the expected-version
post-check), or insert a row between the snapshot and the restore, so that a no-op restore leaves
the wrong state.

### N-2 — MINOR — the restore-post-check-rollback test cannot distinguish a real rollback from a no-op

`src-tauri/crates/maestro-infrastructure/src/sqlite/backup.rs:793-846`. `store.create(&db)` is taken
and the forged snapshot is then restored without any intervening change, so the pre-restore database
and the snapshot content are identical; the assertions (`schema_version()==None`, table `t` present,
one row, no marker) hold whether or not the safety snapshot is re-applied. Mutation M-8 (replace
`copy_snapshot_into(db, &pre_restore.snapshot_path)` with `Ok(())`, keeping the "rolled back"
message) leaves the test green. **Fix:** mutate the live DB after `create` (e.g. `INSERT` a second
row) and assert the post-rollback row count equals the pre-restore one.

### N-3 — MINOR — two new safety controls have no failing test

- `backup.rs:461` (`db.clear_unstartable()` after a verified restore) — mutation M-6 is missed. The
  populated-recovery test passes because `migrate`'s `recover` also clears the marker
  (`migrations.rs:720-726`), so "restore alone un-marks a database" is unproven.
- `migrations.rs:373-384` (secondary refusal of a marked handle in `migrate`) — mutation M-7 is
  missed by the whole suite.
**Fix:** add a marked-DB `open_for_restore` → `restore` → `Db::open` test, and a
`migrate`-on-marked-handle test asserting `DB_UNSTARTABLE`.

### N-4 — MINOR — `without_foreign_key_pragmas` can silently drop statements that share the pragma's line

`migrations.rs:750-767` removes an entire line whenever its trimmed lowercase form starts with
`pragma` + `foreign_keys`, regardless of what follows. The doc says: *"Only whole-line statements are
removed … anything else is left untouched so an unusual statement fails loudly instead of being
silently altered."* That is false for e.g. `PRAGMA foreign_keys = ON; CREATE TABLE x(id);` — the
`CREATE` would be silently dropped (the checksum ledger still covers the unmodified file bytes, so
nothing would notice). No published migration is written that way, so there is no current impact;
**Fix:** suppress only when the statement ends at the newline (modulo `;`/comment), otherwise leave
the line for the post-check to reject.

### N-5 — MINOR — the licence-guard hardening has no automated negative test

The required fix-closed behaviour is real (verified 8/8 above), but the negative cases exist only as
a one-shot log (`docs/iterations/i1.1/TASK-I1.1-005/evidence/qa/LICENCE-GUARD-NEGATIVE-PROBES-20261209.txt`)
produced by a harness that is not in the repo. `scripts/check_licenses.py:98-162` could regress to
the old name-keyed dict without CI noticing (the positive path still passes). **Fix:** add a
`tests/test_license_guard.py` that imports `rust_packages()` and asserts exit 1 for the duplicate /
git-source / removal / drift fixtures against scratch lock copies.

### N-6 — NIT — the recovery message contradicts itself on the populated path

`migrations.rs:472-480` always appends `"; marker: {written|FAILED}"`; on the populated path
`recover` reports *"restored snapshot … and cleared the marker"* (`:720-726`), so the final message
reads `…; recovery: restored snapshot X and cleared the marker; marker: written`. **Fix:** derive the
marker suffix from the marker state at return time, or drop the suffix when recovery reports a clear.

### N-7 — NIT — the fresh-DB test's message assertion is still non-discriminating

Success (`:700-703`) and failure (`:705-708`) messages both contain `"empty pre-migration state"`, so
the assertion at `:1201-1205` cannot tell them apart (the exact criticism round 1 levelled at the old
`"recovery:"` substring). The state assertions carry the proof today, but the message check should be
`!err.message().contains("could not restore")` or similar.

### N-8 — NIT — new unresolved intra-doc link in `Db::open`

`connection.rs:63` links ``[`BackupStore::restore`]`` but `BackupStore` is not in scope in
`connection.rs`; `cargo doc -p maestro-infrastructure` warns: `unresolved link to BackupStore::restore
… no item named BackupStore in scope` (`connection.rs:63`). CI does not run `cargo doc`, so this is
not a gate failure. **Fix:** `[`crate::sqlite::BackupStore::restore`]` or a plain code span.

### N-9 — NIT — `DbErrorCode::RestoreFailed` doc is broader than the code paths

`sqlite/mod.rs:70-72` now says the live database "was rolled back to the safety snapshot taken first,
or … marked unstartable". That is true for the post-check mismatch branch, but pre-copy failures
(`load`, `expected_version`) write nothing, and the initial copy failure propagates via `copied?`
(`backup.rs:405-410`) with no explicit safety-snapshot re-apply or marker; the DB is left unchanged
only because SQLite rolls back the destination write transaction on an incomplete backup. **Fix:**
scope the sentence to the post-check branch.

### N-10 — NIT — `reset_to_empty_removes_every_user_object` does not assert the object kinds it seeds

`connection.rs:651-690` seeds a table, a view, an index and a trigger, then asserts only
`schema_version() == None` and `table_names().is_empty()`. Dropping tables auto-drops the index and
trigger but not the view; mutation M-9 (skip `view` drops) still passes. **Fix:** assert the
`sqlite_master` type/name set (table/view/trigger/index) is empty, as
`the_migrated_schema_matches_the_contract_snapshot` does per type.

### N-11 — NIT — fix-log evidence claims are stronger than the assertions

`FIX-LOG.md` §3 says the populated test asserts version and table set "byte-for-byte"
(it compares only the version string and table names) and that the post-check test proves "the safety
snapshot is restored (same version, rows, startable)" (M-8 shows the state would be the same without
the restore). Evidence-doc precision only; no code impact.

## 5. Invariant re-checks (must not have regressed)

| # | Invariant | Result | Evidence |
|---|---|---|---|
| 1 | All changed paths inside approved write scopes | **PASS** | fix diff touches only `docs/**` (WP-002 `evidence/` + card `docs/`), `scripts/check_licenses.py`, `src-tauri/Cargo.toml`, `src-tauri/crates/maestro-infrastructure/**`; card scopes `TASK-I1.1-005.md:85-99`; no out-of-scope path |
| 2 | `docs/tasks/tasks.yaml` zero diff vs `main` | **PASS** | `git diff main -- docs/tasks/tasks.yaml` empty (`main` = `4f71f57` = merge-base) |
| 3 | `task_spec_sha256` matches card blob | **PASS** | sha256(`HEAD:docs/tasks/cards/TASK-I1.1-005.md`) = `e245b3e1a3cb627c8663b4b00b215ae26977416a3e0d4434bce90a552552c55f` = `TASK-EXECUTION-PLAN.yaml:8` = the 005 entry in `tasks.yaml` |
| 4 | No client surface / IPC / contracts change (DB-core-only under A′) | **PASS** | `git diff --stat main...HEAD -- contracts/ src/ src-tauri/desktop/` is empty; fix diff adds no `db.*` command |
| 5 | `FILE_INDEX` / `SHA256SUMS` consistency | **PASS** | declared `File count: 261` = 261 path lines = 261 unique paths = 261 sums entries; path sets equal; neither manifest self-lists |
| 6 | Hashes equal to blobs at this SHA | **PASS** | all **261/261** `SHA256SUMS` entries recomputed from `git cat-file blob HEAD:docs/<path>` — 0 mismatches; all 11 non-manifest docs files changed vs `main` are listed |
| 7 | `src-tauri/Cargo.lock` unchanged by the fix; digest current | **PASS** | not in `a572853...038630f`; blob sha256 = `099d7fe1d42480d433881e274d6b037e80143249f941b7a41690a91695204d3b` = `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256` |
| 8 | Formatting / lint / tests | **PASS** | `cargo fmt --all --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace` **81 passed / 0 failed** (infra **50**), exit 0 |
| 9 | Python guards | **PASS** | `check_licenses.py` (Rust 7 + 21 pinned), `test_schema_invariants.py`, `lint_sql.py` (6 files), `test_document_contracts.py`, `test_doc_encoding.py` (2245 files), `test_task_readiness.py` (132), `test_client_validation_contracts.py` — all exit 0 |
| 10 | Worktree untouched | **PASS** | `git rev-parse HEAD` == reviewed SHA; `git status --porcelain` empty after every command; builds used `CARGO_TARGET_DIR` under scratch |

Extra check: the three archived reviewer/QA/SEC/client reports committed under
`docs/iterations/i1.1/TASK-I1.1-005/evidence/` are byte-identical (LF-normalised) to the round-1
scratch originals — the fix did not rewrite its own evidence.

## 6. AC evidence sufficiency

**AC-01 (empty-DB create/upgrade/backup-restore) — sufficient at DB-core level (with the approved
client deferral).** Real `cargo test --workspace` at this SHA (81/81) exercises the full chain
(`0001→0003→0004`, terminal `1.4.0`), the contract-snapshot object-set comparison, backup-vs-file-copy
contrast, and delete-then-restore. `G-CLIENT` remains deferred to TASK-I1.1-016 by the approved A′
(PCR-001); nothing here claims a client PASS.

**AC-02 (failed migration leaves no half-usable state) — sufficient for the defect that was found;
partially sufficient for the populated restore path.**
- *Sufficient:* the fresh-DB failure path (the actual Windows BLOCKER) is now asserted by observable
  state (no schema version, no user tables, marker present) and a refused restart; mutation M-2 shows
  the old bug is caught, and mutation M-1 shows marker enforcement is caught.
- *Not sufficient as a proof of the restore mechanism:* the populated auto-restore test (N-1) and the
  restore-post-check rollback test (N-2) pass with the copy stubbed out (M-3/M-8), because the
  compared pre/post states are identical. The restore mechanism itself is separately proven by
  `restore_brings_back_a_deleted_row` (content) and `upgrading_a_populated_database_snapshots_it_first`
  (version change after a real restore), and I read the recovery path line by line; so I accept the
  production behaviour but not the claim that these two tests *prove* it. Tightening them is a
  non-blocking follow-up, recommended before the 016 client backfill (where a populated upgrade is
  actually exercised).

## 7. Commands run (all read-only w.r.t. the worktree; scratch target dirs)

| Command | cwd | exit | Result |
|---|---|---|---|
| `cargo test -p maestro-infrastructure --lib --locked --offline` | `src-tauri` | 0 | 50 passed / 0 failed |
| `cargo test --workspace --locked --offline` | `src-tauri` | 0 | 81 passed / 0 failed |
| `cargo fmt --all --check` | `src-tauri` | 0 | no diff |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | `src-tauri` | 0 | no warnings |
| `cargo doc -p maestro-infrastructure --no-deps` | `src-tauri` | 0 | 2 rustdoc warnings (N-8 + pre-existing private-link) |
| `python scripts/check_licenses.py` | repo root | 0 | PASS (7 members, 21 pinned) |
| `python tests/test_schema_invariants.py` | repo root | 0 | ALL INVARIANT TESTS PASSED |
| `python scripts/lint_sql.py` | repo root | 0 | PASS (6 files) |
| `python tests/test_document_contracts.py` / `test_doc_encoding.py` / `test_task_readiness.py` / `test_client_validation_contracts.py` | repo root | 0 | PASS each |
| independent manifest verifier (scratch) | — | 0 | 261/261/261, sets equal, all 261 blob hashes match |
| independent licence probes (real `rust_packages`/`main`, scratch lock) | — | 0 | 8/8 cases as expected (control pass; 7 fail-closed) |
| mutation harness (scratch `git archive` copy of HEAD) | scratch | — | M-1/2/4/5 caught; M-3/6/7/8/9 missed (see §3.2) |

**Limitations.** I did not run `G-CLIENT` (approved deferral; no `db.*` surface exists at this SHA)
and did not build a desktop client. I did not run CI (local toolchain is newer than the CI pin); the
repo's own CI run at the round-1 SHA is not evidence for this SHA, and the fix log's self-check is not
a gate. Mutation testing used a scratch copy, so the read-only worktree was never modified.

## 8. Decision

**APPROVE** at `038630f1d43b5e073e2c4130be30b3f1769041ee`.

**Basis:** the round-1 BLOCKER and all three MAJORs are functionally closed and independently
reproduced (fresh-DB recovery by mutation M-2, marker enforcement by M-1, FK order by M-4/M-5,
licence guard by 8/8 probes); scope, `tasks.yaml`, the card hash, the no-client-surface constraint and
the 261-entry documentation manifests all hold; fmt/clippy/81 tests are green on this exact SHA.
No BLOCKER and no MAJOR remains.

**Non-blocking follow-ups (recommended, not required for merge):** N-1/N-2/N-3 (strengthen the three
recovery tests; do this before the 016 client backfill), N-4 (harden `without_foreign_key_pragmas`
before any new migration is authored), N-5 (add the licence-guard negative test), and the NITs.
`G-CLIENT` remains `DEFERRED_TO_TASK-I1.1-016`; this review does not change that, and the 005
completion evidence must keep using `gate_status=deferred_to_task_i1.1-016`, never `PASS`.

— Independent Code Reviewer, round 2, `CR2-I1.1-005-20261208T171146Z`
