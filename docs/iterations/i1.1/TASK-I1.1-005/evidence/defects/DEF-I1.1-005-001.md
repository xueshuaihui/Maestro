# DEF-I1.1-005-001 — a failed restore could return an error after replacing the live database

| Field | Value |
|---|---|
| Defect id | `DEF-I1.1-005-001` |
| Task | `TASK-I1.1-005` (completed; this is a **post-completion defect fix**) |
| Source | independent CR of `TASK-I1.1-016`, review `CR-I1.1-016-20261208T181057Z`, finding **M-6** |
| Prior 005 records | `SEC-R2-02` (NIT, accepted residual) and QA `F-004` in the round-2 evidence; both pointed at the same early return |
| Severity | MAJOR (a caller-visible error can leave the live database in an unexpected state) |
| Affected code | `src-tauri/crates/maestro-infrastructure/src/sqlite/backup.rs`, `BackupStore::restore` |
| Fix branch | `fix/DEF-I1.1-005-001` from `origin/main` @ `1bb58d2648b8027211aa09ad58378acea6a411df` |
| Status | **FIXED** on the branch, with a deterministic regression test; **not merged** (the lead sequences the merge after the in-flight 016 work) |
| Task state | **unchanged**: `docs/tasks/tasks.yaml`, the 005 card and both `TASK-I1.1-005`/`TASK-I1.1-016` status/claim fields are untouched |

## 1. Defect

`BackupStore::restore` documents and the 005 evidence claimed the invariant: *a restore
either succeeds, or leaves the pre-restore state (or an explicitly unstartable
database)*. The pre-fix code did not implement that for every failure after the live
database had been touched.

The restore order was:

1. `load(id)` (checksum-verified snapshot) and the `expected_version` gate;
2. `create(db)` — the automatic pre-restore safety snapshot;
3. `copy_snapshot_into(db, snapshot)` — this **replaces the live database's content**;
4. `copied?`;
5. `let observed = db.schema_version()?;`;
6. only the `observed != metadata.schema_version` branch rolled back to the safety
   snapshot (or marked unstartable).

Steps 4 and 5 returned early, via `?`, **before** reaching the rollback/marker code.
If the failure happened after the copy had already replaced the live database, the
method returned an error while leaving the live database replaced and **not** marked
unstartable. The 016 command layer would then report `DB_RESTORE_FAILED` (or the raw
post-check code) and record a failure, while the restore had not left the
pre-restore state.

The post-verification steps `db.set_foreign_keys(true)?` and `db.clear_unstartable()?`
had the same shape: an error there also returned with the live database already
holding the requested snapshot, contradicting "either succeeds or leaves the
pre-restore state".

## 2. Trigger

The important, deterministic trigger is a malformed snapshot whose failure is only
detectable **after** the copy: `BackupStore::load` verifies the snapshot bytes against
the metadata checksum, but the metadata checksum is not a signature. A snapshot file
that is a valid SQLite database whose `schema_meta.value` has a non-TEXT type:

* passes `load` (checksum rewritten to match) and the `expected_version` gate (the
  metadata still says `1.4.0`);
* is copied successfully by the online backup API, replacing the live database;
* makes `db.schema_version()` fail with `InvalidColumnType`, because it reads
  `schema_meta.value` as `String`.

With the pre-fix code that error returns directly from step 5. The live database now
contains the malformed snapshot and no `.unstartable` marker exists.

A second, related window is the plain copy failure at step 4 (I/O error, unreadable
source). SQLite documents that when `sqlite3_backup_finish()` runs before
`SQLITE_DONE`, the destination write transaction is rolled back, so the live file is
usually left unchanged — this is the reasoning recorded in `SEC2-I1.1-005` §
"restore rollback-to-safety-snapshot". The pre-fix code nevertheless returned an
error before the promised explicit rollback/marker, i.e. it relied on that implicit
SQLite behaviour instead of implementing the documented invariant. The fix makes
both windows explicit.

The pre-fix reproduction uses only public API and real files; there is no timing
dependence (no race, no thread, no clock).

## 3. Pre-fix evidence (fails against the base code)

A throwaway worktree at base `1bb58d2648b8027211aa09ad58378acea6a411df` was created
and **only the new test functions were appended** to `backup.rs`; the production code
was left at the base (it still contains `copied?;` and `let observed = db.schema_version()?;`).
Executed with an isolated `CARGO_TARGET_DIR`:

```text
$ cargo test -p maestro-infrastructure --lib a_restore_that
running 3 tests
test sqlite::backup::tests::a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot ... ok
test sqlite::backup::tests::a_restore_that_cannot_read_the_snapshot_leaves_the_live_database_alone ... ok
test sqlite::backup::tests::a_restore_that_fails_after_replacing_the_live_database_rolls_back ... FAILED

---- sqlite::backup::tests::a_restore_that_fails_after_replacing_the_live_database_rolls_back stdout ----
thread '...' panicked at crates\maestro-infrastructure\src\sqlite\backup.rs:938:9:
the pre-restore table must be back, got ["schema_meta", "sentinel"]

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 49 filtered out
```

(The `:938` in the panic location is the appended test inside the scratch copy; the
base production `backup.rs` is 856 lines and its production code was not edited.)
Exit code **101**. The assertion that failed is the observable end state: after the
failed restore the live database contained the forged snapshot's `sentinel` table
instead of the pre-restore `t` table. The pre-fix error code was also the raw
`DB_MIGRATION_POSTCHECK_FAILED` from `schema_version()`, not the stable
`DB_RESTORE_FAILED` the API documents for restore failures.

The second test passed pre-fix because an unreadable snapshot fails before anything
can be observed on the live database; it is a regression guard for the new explicit
fail-closed path, not a reproduction of the replaced-database window.

## 4. Root cause

Pre-fix `src-tauri/crates/maestro-infrastructure/src/sqlite/backup.rs`:

* `:400` `let pre_restore = self.create(db)?;` — the safety snapshot exists from here.
* `:405` `let copied = copy_snapshot_into(db, &record.snapshot_path);` — the live
  database is replaced by this call.
* `:410` `copied?;` — **early return**, no rollback, no marker (depends on SQLite's
  implicit rollback of an incomplete destination transaction).
* `:412` `let observed = db.schema_version()?;` — **early return on error**, with the
  live database already replaced and no rollback, no marker.
* `:412-459` the rollback/unstartable handling existed **only** inside
  `if observed != record.metadata.schema_version`.
* `:460-461` `db.set_foreign_keys(true)?; db.clear_unstartable()?;` — further early
  returns after the live database already holds the snapshot.

The guarantee was implemented for one of four post-copy outcomes.

## 5. Correction to the 005 completion evidence

`TASK-I1.1-005`'s completion evidence **overstated the guarantee for mid-copy
failures**, and this note is the correction a later reader should use:

* `evidence/FIX-LOG.md` § "CR-005-006 — a failed restore post-check rolls back"
  describes the safety-snapshot re-apply only for the *version-mismatch* case, while
  the `DbErrorCode::RestoreFailed` doc comment and the task-level guarantee were
  written as if every restore failure did this.
* Round-2 security review `SEC2-I1.1-005` already recorded the concrete hole as
  `SEC-R2-02` ("`restore`'s post-copy `schema_version()` read can return without
  rollback or marker"), and recommended mapping that read error to the
  rollback/unstartable path. It was carried as an accepted NIT with follow-up
  `TASK-I1.1-016`; QA `F-004` is the related unknown-version early return.
* Because 005 was already marked completed, the correction could not be made by
  editing another role's verdict or the task state. This file is the additive
  correction; `evidence/FIX-LOG.md` now carries a pointer to it, and the false
  guarantee is fixed in code with a failing-before/passing-after test.
* No gate verdict in the 005 evidence is changed by this fix; QA/CR of this branch
  must issue its own verdicts.

## 6. Fix

`BackupStore::restore` now treats the first byte written by the copy as the start of
the fail-closed region. A new helper
(`backup.rs:469` `fn fail_closed(db, pre_restore, detail) -> DbError`) does exactly
one of two things and always returns an error:

1. re-applies the automatic pre-restore safety snapshot with
   `copy_snapshot_into`, then proves the schema version equals
   `pre_restore.metadata.schema_version`; the message says the live database "was
   rolled back to the safety snapshot … and is unchanged"; or
2. if the rollback copy fails or its version cannot be proven, writes the
   `.unstartable` marker with the stable code `DB_RESTORE_FAILED` (and reports a
   failed marker write in the returned message, as before).

Every post-copy outcome that can fail now routes through that helper
(`backup.rs:402-453`):

* copy failure (`copied` error) — `backup.rs:416-420`;
* post-copy `schema_version()` **read** failure — `backup.rs:422-429` (the reproduced
  defect);
* post-copy version mismatch — `backup.rs:430-437` (same behaviour as before, now
  shared);
* `set_foreign_keys(true)` / `clear_unstartable()` failure after the verified copy —
  `backup.rs:439-453`.

Preserved guarantees (not weakened):

* `expected_version` validation still happens before the safety snapshot and before
  any write (`backup.rs:389-400`);
* the pre-restore safety snapshot is still created before anything is written
  (`backup.rs:402`);
* the `.unstartable` marker is still cleared only after a verified copy
  (`backup.rs:444-447`);
* no arbitrary paths and `BackupId` validation are untouched;
* the restore success path and `RestoreOutcome` are unchanged.

The restore doc comment (`backup.rs:369-382`) now states the fail-closed invariant
for every post-copy failure instead of only the version-mismatch case.

## 7. New tests

`src-tauri/crates/maestro-infrastructure/src/sqlite/backup.rs`:

1. `a_restore_that_fails_after_replacing_the_live_database_rolls_back`
   (`backup.rs:918`) — builds a versioned live database with a `t` row, takes a
   snapshot, diverges the live database, forges the snapshot bytes into a readable
   SQLite database with an INTEGER `schema_meta.value`, rewrites the recorded
   checksum so `load` accepts it, and calls `restore`.
   Asserts: the returned error is `DB_RESTORE_FAILED` saying the safety snapshot was
   re-applied; the live database is back at version `1.4.0` with the pre-restore `t`
   rows and **no** `sentinel` table; no `.unstartable` marker; and a subsequent
   `Db::open` starts and sees the pre-restore data.
   **Fails pre-fix (exit 101, see §3), passes post-fix.**
2. `a_restore_that_cannot_read_the_snapshot_leaves_the_live_database_alone`
   (`backup.rs:1015`) — a checksum-consistent but unreadable snapshot makes the copy
   fail; asserts `DB_RESTORE_FAILED`, the pre-restore version/rows, no marker, and a
   clean re-open. Guards the copy-failure branch of the new helper.

The pre-existing test
`a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot` is unchanged
and still passes; its assertions (error says "rolled back", version/table/rows and
startability restored) remain valid because the shared helper produces the same
failure code and the same "rolled back … and is unchanged" wording.

## 8. Residual risk

* The rollback proof is schema-version equality (the same proof the pre-existing
  mismatch path used). The actual content guarantee comes from the copy being a
  complete online-backup copy of the safety snapshot; the version is a sanity check,
  not the mechanism. Row-level identity is not separately re-read.
* A crash/power loss *between* the successful copy and the rollback/marker leaves the
  live file at the last committed state (a valid SQLite database, at either the
  requested or the pre-restore version) with no marker; it is not a half-written
  file, but it is not automatically repaired on the next start either. This window
  predates the defect and is not widened by the fix.
* If the safety snapshot itself is tampered with or deleted (same-user file write,
  the accepted SEC-09 threat model), the rollback can fail; the database is then
  marked unstartable rather than left unmarked. A same-user attacker who rewrites
  both a snapshot and its metadata can still influence what a restore produces —
  pre-existing and outside this fix's scope.
* A finalisation (`PRAGMA`/marker) failure is rolled back at the content level, but
  the fix does not re-assert connection PRAGMAs on that error path; the caller sees
  the error and the defined file state (pre-restore content or unstartable marker).
* Only `BackupStore::restore` was changed. `MigrationRunner::recover` already had its
  own rollback logic and is untouched.
* The helper's "cannot prove the rollback → unstartable marker" branch is not
  deterministically reachable through the public API (the safety snapshot is
  created immediately before the copy and is not exposed to mutation in-process), so
  the new tests assert the rollback branch. That branch is the pre-existing fallback
  preserved by the refactor, not new behaviour; forcing it would need a test-only
  fault hook, which this fix deliberately avoids adding to production code.

## 9. Verification matrix (this branch)

Commands run in `C:\Users\xuesh\.maestro\worktrees\maestro-def-005`; Rust commands
with `cwd=src-tauri`.

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | `cargo fmt --all --check` | 0 | clean |
| 2 | `cargo clippy --workspace --all-targets -- -D warnings` | 0 | clean |
| 3 | `cargo test --workspace` | 0 | **83 passed, 0 failed, 0 ignored** (14 adapters + 4 application + 3 daemon + 5 domain + 52 infrastructure + 3 ipc + 2 ports; 0 doc-tests) |
| 4 | `python3 tests/test_schema_invariants.py` | 0 | `ALL INVARIANT TESTS PASSED` |
| 5 | `python3 scripts/check_licenses.py` | 0 | PASS (run after `pnpm install --frozen-lockfile`; the fresh worktree had no `src/node_modules`, which the guard needs for the node inventory) |
| 6 | `python3 scripts/lint_sql.py` | 0 | `lint_sql: PASS (6 file(s))` |
| 7 | `python3 tests/test_document_contracts.py` | 0 | PASS |
| 8 | `python3 tests/test_doc_encoding.py` | 0 | PASS (strict UTF-8 decode) |
| 9 | `python3 tests/test_task_readiness.py` | 0 | PASS |
| 10 | `python3 tests/test_client_validation_contracts.py` | 0 | PASS |
| 11 | `python3 scripts/ci_plan_sync.py` (throwaway LF worktree) | 0 | PASS |
| 12 | `sha256sum -c SHA256SUMS.txt` (throwaway LF worktree, `cwd=docs`) | 0 | all entries OK, 0 failed |
| 13 | `git diff origin/main -- docs/tasks/tasks.yaml` | 0 | empty (no task-state change) |
| 14 | pre-fix reproduction (§3) | 101 | expected failure of the new test against the base code |

The 81-test suite recorded by the 005 completion evidence is now **83**: the existing
81 tests are unchanged and green, plus the two new restore tests.

## 10. Scope discipline

* Product change: `src-tauri/crates/maestro-infrastructure/src/sqlite/backup.rs` only.
* Evidence: this file, an additive correction section at the end of
  `evidence/FIX-LOG.md`, an additive `post_completion_defects` entry in
  `evidence/result.json`, and the two rebuilt docs manifests.
* Not changed: `docs/tasks/tasks.yaml`, the 005 card, any task status/claim field,
  contracts, migrations, `Cargo.lock`, CI workflow/plan, and every other role's
  verdict/report.
