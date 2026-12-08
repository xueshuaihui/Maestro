# FIX-LOG — TASK-I1.1-005 (fix attempt 2)

| Field | Value |
|---|---|
| task | `TASK-I1.1-005` — SQLite migration / backup / restore core |
| rejected head | `a572853fff0386807d83e23357908effd1a1f701` (PR #70) |
| fix head | the commit that contains this file (recorded on PR #70) |
| base | `main` @ `4f71f57` |
| date (local) | 2026-12-09 |
| role | Fix Implementer (independent of CR / QA / G-SEC / client verifiers) |

> **Boundary statement.** This is the implementer's fix record, not a gate result.
> The four independent reviewers must re-run their own gates on the new Head SHA;
> an exit code in §4 means "the implementer's self-check command exited 0", never
> "G-CR / G-AUTO / G-INT / G-SEC / G-CLIENT passed".

## 0. Sources and scope

Rejected at `a572853`. Archived source reports (this PR's evidence):

- `evidence/reviews/REVIEW-CR-I1.1-005-20261208T164616Z.md` — CHANGES_REQUESTED (1 BLOCKER, 3 MAJOR, 5 MINOR, 4 NIT)
- `evidence/qa/QA-I1.1-005-20261208T163959Z.md` + `evidence/qa/summary.json` — PASS on QA-owned gates with F-001..F-004
- `evidence/security/SEC-I1.1-005-20261208T165153Z.md` — PASS_WITH_NON_BLOCKING_RESIDUAL (2 MAJOR, 4 MINOR, 3 NIT)
- `evidence/verifier/CLIENT-VERIFY-I1.1-005-20261208T164820Z.md` — `gate_status: DEFERRED_TO_TASK-I1.1-016`

Write scope stayed inside the card + PCR-002 list: only
`src-tauri/crates/maestro-infrastructure/src/sqlite/`, `src-tauri/Cargo.toml`,
`src-tauri/crates/maestro-infrastructure/Cargo.toml`, `scripts/check_licenses.py`
and `docs/`. No client surface, no IPC command, no contract change, no
`src-tauri/desktop`, no `src/`; `src-tauri/Cargo.lock` is unchanged.
`docs/tasks/tasks.yaml` is byte-identical to `origin/main`.

## 1. Finding-by-finding disposition

| id | severity | status | file:line | proving test / evidence |
|---|---|---|---|---|
| CR-005-001 | BLOCKER | **FIXED** | `sqlite/connection.rs:330` (`reset_to_empty`), `sqlite/migrations.rs:690` (`recover`) | `a_failing_migration_leaves_the_fresh_database_empty_and_unstartable`; `reset_to_empty_removes_every_user_object` |
| SEC-03 | MAJOR | **FIXED** | same as CR-005-001 | same tests (in-place reset works on Windows) |
| CR-005-002 | MAJOR | **FIXED** | `sqlite/connection.rs:59-115` (`open`/`open_for_restore`), `:300` (`clear_unstartable`), `sqlite/migrations.rs:373`, `sqlite/backup.rs:461` | `open_refuses_a_marked_database_until_the_escape_hatch_clears_it`; `a_failing_migration_...unstartable`; `a_failing_upgrade_restores_the_pre_migration_snapshot` |
| SEC-04 | MINOR | **FIXED** | same as CR-005-002 | same tests |
| CR-005-003 | MAJOR | **FIXED** | `sqlite/migrations.rs:1174`, `:1231`, `:1288`, `:1329` | three new tests below + strengthened `a_wrong_expected_version_fails_the_post_check` |
| CR-005-004 | MAJOR | **FIXED** | `scripts/check_licenses.py:127-152` (multiset `Counter`) | `evidence/qa/LICENCE-GUARD-NEGATIVE-PROBES-20261209.txt` (probe a: exit 1) |
| SEC-01 | MAJOR | **FIXED** | same as CR-005-004 | same probe log |
| SEC-02 | MINOR | **FIXED** | `scripts/check_licenses.py:52,156-160` (source pin) | same probe log (probe b: exit 1) |
| CR-005-005 | MINOR | **FIXED** | `sqlite/migrations.rs:522-590` (rollback failures appended), `sqlite/mod.rs:101-108` | `a_failing_self_transacting_migration_is_rolled_back`; doc now matches code |
| CR-005-006 | MINOR | **FIXED** | `sqlite/backup.rs:381-466` (post-check → safety-snapshot rollback / unstartable) | `a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot` |
| CR-005-007 | MINOR | **FIXED** | `src-tauri/Cargo.toml:22` (PCR-I1.1-005-002) | `cargo fmt --check` / clippy / grep |
| CR-005-008 | MINOR | **FIXED** | `sqlite/migrations.rs:485-525,618-640,750` | `migration_bodies_cannot_override_foreign_key_off`; success test asserts FK is ON after migrate |
| CR-005-009 | MINOR | **FIXED** | `sqlite/migrations.rs:69-80` (doc corrected) | `loads_every_published_migration_in_order` guards the shipped declaration↔file parity |
| CR-005-010 | NIT | **FIXED** | `src-tauri/crates/maestro-infrastructure/Cargo.toml:14-18` | comment now points at `test_support.rs`, no phantom dev-dependency |
| CR-005-011 | NIT | **ACCEPTED-RESIDUAL** | — | recorded in §5 (no code churn; rationale below) |
| CR-005-012 | NIT | **FIXED** | `sqlite/backup.rs:282,404-409,504` (`remove_snapshot_sidecars`) | `a_stale_snapshot_sidecar_is_ignored_and_removed`; sidecar assertions in `restore_brings_back_a_deleted_row` |
| CR-005-013 | NIT | **FIXED (evidence)** | `evidence/verifier/...`, this file | client report + this log carry `gate_status: DEFERRED_TO_TASK-I1.1-016`; no PASS anywhere |
| QA F-001 | Medium | **FIXED** | as CR-005-001/003 | fresh-DB test asserts post-condition, not `"recovery:"` substring |
| QA F-002 | Medium | **FIXED** | as CR-005-003(b) | `a_failing_upgrade_restores_the_pre_migration_snapshot` |
| QA F-003 | Low | **ACCEPTED-RESIDUAL** | — | repo-wide plan-guard gap, not introduced by 005; recorded in §5 |
| QA F-004 | Low | **ACCEPTED-RESIDUAL** | — | reasoning in §5 (no mutation, fail-closed at the API) |

## 2. What changed, finding by finding

### CR-005-001 / SEC-03 — Windows fresh-DB discard really restores the pre-migration state

The old `recover(None)` called `std::fs::remove_file(self.db.path())` while the `Db`
still held the only connection. The bundled SQLite VFS opens the main database
without `FILE_SHARE_DELETE`, so on Windows that delete fails with os error 32 and
the half-migrated file survived — while the test only asserted the unconditional
`"recovery:"` substring.

The fresh path now calls `Db::reset_to_empty()` (`connection.rs:330`): through the
live connection it rolls back any open transaction, turns `foreign_keys` off,
`DROP`s every user object (table/view/trigger/index), checkpoints the WAL and
restores `foreign_keys = ON`. That reaches the same observable precondition as a
deleted file — a valid database with no user tables and no
`schema_meta.schema_version` — on every OS, and it is demonstrably the pre-migration
state for a fresh database, which by definition had no tables. The test now
asserts `schema_version() == None`, `table_names().is_empty()`, that an ordinary
`Db::open` is refused with `DB_UNSTARTABLE`, and that the documented escape hatch
clears the marker.

### CR-005-002 / SEC-04 — the marker is enforced, with an escape hatch

- `Db::open` refuses a marked database with stable code `DB_UNSTARTABLE`
  (`connection.rs:81`), telling the operator to restore from a snapshot or use the
  escape hatch.
- `MigrationRunner::migrate` refuses too (`migrations.rs:373`), so a handle that
  became marked mid-process cannot retry against the file.
- `Db::open_for_restore` (`connection.rs:77`) is the explicit bypass, documented as
  such; `Db::clear_unstartable` (`connection.rs:300`) is public because a discarded
  fresh database has no snapshot to restore and would otherwise wedge the next
  start.
- `BackupStore::restore` clears the marker only after its post-check passes
  (`backup.rs:461`).

### CR-005-003 — AC-02 evidence

- `a_failing_migration_leaves_the_fresh_database_empty_and_unstartable` asserts the
  frozen output contract (empty pre-migration schema + marker) and the refused start.
- `a_failing_upgrade_restores_the_pre_migration_snapshot` loads the real V1.3
  fixture, injects a failing `0004`, and asserts the error reports the restored
  snapshot and cleared marker, then version and table set are byte-for-byte the
  captured pre-migration values, and an ordinary open succeeds.
- `a_failing_self_transacting_migration_is_rolled_back` calls `apply_one` directly
  (going through `migrate` would run recovery and hide the branch) with a script
  carrying `BEGIN IMMEDIATE` and a syntax error, then asserts the transaction is
  closed (autocommit) and the partial table was rolled back.
- `migration_bodies_cannot_override_foreign_key_off` covers the self-transacting
  success-then-post-check-failure path (see CR-005-008).
- `a_wrong_expected_version_fails_the_post_check` now also asserts the empty
  database, so it is no longer OS- and recovery-outcome-blind.

### CR-005-004 / SEC-01 / SEC-02 — licence guard fails closed

`rust_packages()` now collects `(name, version, source)` blocks and compares a
`Counter` of `(name, version)` against the pinned inventory, so a second version of
a pinned crate is an extra multiset entry (and a duplicate name with differing
versions is reported explicitly). Every third-party source must equal
`registry+https://github.com/rust-lang/crates.io-index`, so re-sourcing a pinned
`name@version` from a git/`[patch]` URL fails. The current lock has one version per
name and only crates.io sources, so this is guard hardening with no lock churn.

### CR-005-005 — rollback failures are no longer swallowed

Both rollback sites append a failed rollback to the returned `DbError` instead of
discarding it (`migrations.rs:522-590`). The `DbError` doc comment now states the
precise guarantee (caller-facing failures are never dropped; best-effort sidecar
cleanup is documented where it happens).

### CR-005-006 — a failed restore post-check rolls back

After the copy, if the observed version disagrees with the snapshot's metadata,
`restore` copies the safety snapshot taken at the start back into the live
database, verifies the version, and returns `DB_RESTORE_FAILED` saying the database
was rolled back and unchanged. If even that rollback cannot be proven, it marks
the database unstartable (and reports if even the marker cannot be written).

### CR-005-007 — citation

`src-tauri/Cargo.toml:22` now cites `PCR-I1.1-005-002` (the D-K7' dependency-policy
PCR), not PCR-001.

### CR-005-008 — foreign-key order matches the approved plan

- `apply_pending` sets `foreign_keys = OFF` before starting (`migrations.rs:485`),
  in autocommit as SQLite requires.
- Migration bodies can no longer override it: `without_foreign_key_pragmas`
  (`migrations.rs:750`) suppresses a whole-line `PRAGMA foreign_keys = …` before
  execution. This is the only way to honour the plan without editing a published
  migration file (forbidden by the card's non-goals), and the file's checksum
  ledger still covers the original bytes. The suppression is documented as a
  control the processed data cannot override.
- `post_check` first asserts `PRAGMA foreign_keys` is still `0`, then runs
  `PRAGMA foreign_key_check`; only after the check passes does `apply_pending`
  restore `foreign_keys = ON` (`migrations.rs:496-499,618-640`).

### CR-005-009 — doc truth

The `PUBLISHED_MIGRATIONS` doc no longer claims `load_migrations` rejects a
declaration without a file. It states the two real guarantees: files without a
declaration are rejected by the loader, and the shipped directory's
declaration↔file parity is asserted by `loads_every_published_migration_in_order`
(the loader is intentionally usable on partial directories).

### CR-005-010 — dangling dev-only comment

Rewritten to point at `src/sqlite/test_support.rs` and to state that there is no
dev-dependency.

### CR-005-012 — snapshot sidecars

`create_with_id` removes `-wal`/`-shm` left by the dropped destination connection;
`restore` removes residue before opening the snapshot (so SQLite cannot read a
stale sidecar as data) and after closing it. A pre-existing stale `-wal` is
ignored and removed, and no sidecar is left in the backup store after either
operation.

## 3. New / renamed tests (AC-02 evidence)

All in `sqlite::migrations::tests`, `sqlite::backup::tests`, `sqlite::connection::tests`:

| test | proves |
|---|---|
| `a_failing_migration_leaves_the_fresh_database_empty_and_unstartable` (renamed from `a_failing_migration_leaves_nothing_behind`) | fresh failure → empty schema + marker + refused start + escape hatch |
| `a_failing_upgrade_restores_the_pre_migration_snapshot` | populated failure → `recover(Some(backup))` restores version + table set, clears marker |
| `a_failing_self_transacting_migration_is_rolled_back` | script-owned `BEGIN`/`COMMIT` failure → rollback closes transaction, no partial DDL |
| `migration_bodies_cannot_override_foreign_key_off` | FK stays OFF through the body; post-commit check catches the orphan; failure is `DB_MIGRATION_POSTCHECK_FAILED` |
| `a_wrong_expected_version_fails_the_post_check` (strengthened) | rejected run leaves the pre-migration empty DB |
| `open_refuses_a_marked_database_until_the_escape_hatch_clears_it` | fail-closed open, explicit escape hatch, cleared DB opens again |
| `reset_to_empty_removes_every_user_object` | every object kind drops; connection returns to `foreign_keys=ON`/WAL |
| `a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot` | post-check failure restores the safety snapshot (same version, rows, startable) |
| `a_stale_snapshot_sidecar_is_ignored_and_removed` | stale `-wal` ignored, restore succeeds, sidecar removed |
| `a_fresh_database_skips_the_v1_1_data_upgrade` (extended) | successful migrate restores `foreign_keys = ON` only after the check |

## 4. Verification run (implementer self-check; re-run by reviewers on the new Head)

| # | command | cwd | exit | observed |
|---|---|---|---|---|
| 1 | `cargo fmt --all --check` | `src-tauri` | 0 | no diff |
| 2 | `cargo clippy --workspace --all-targets -- -D warnings` | `src-tauri` | 0 | no warnings |
| 3 | `cargo test --workspace` | `src-tauri` | 0 | 81 passed, 0 failed, 0 ignored; `maestro-infrastructure` 50 (was 43) |
| 4 | `python3 tests/test_schema_invariants.py` | repo root | 0 | `ALL INVARIANT TESTS PASSED`, `foreign_key_check []` |
| 5 | `python3 scripts/check_licenses.py` | repo root | 0 | `PASS (Rust: 7 local members, 21 pinned third-party; …)` |
| 5a | licence negative probe (a): duplicate version of pinned `sha2` | scratch copy | 1 | unpinned `sha2@0.10.8` + multiple-version diagnostic |
| 5b | licence negative probe (b): git source for `rusqlite@0.43.0` | scratch copy | 1 | non-registry source diagnostic |
| 5c | licence negative probe (c): control | scratch copy | 0 | PASS (21 pinned) |
| 6a | `python3 scripts/lint_sql.py` | repo root | 0 | `PASS (6 file(s))` |
| 6b | `python3 tests/test_document_contracts.py` | repo root | 0 | PASS |
| 6c | `python3 tests/test_doc_encoding.py` | repo root | 0 | PASS (UTF-8 strict) |
| 6d | `python3 tests/test_task_readiness.py` | repo root | 0 | PASS |
| 6e | `python3 tests/test_client_validation_contracts.py` | repo root | 0 | PASS |
| 6f | `python3 scripts/ci_plan_sync.py` (LF worktree) | repo root | 0 | 17 steps mirror `ci.yml`; lock digest current |
| 6g | `python3 tests/test_ci_plan_sync_guard.py` (LF worktree) | repo root | 0 | PASS |
| 7 | `sha256sum -c SHA256SUMS.txt` (throwaway LF worktree) | `docs` | 0 | 261 OK, 0 FAILED |
| 8 | `git diff origin/main -- docs/tasks/tasks.yaml` | repo root | — | empty |

Raw licence-guard probe output: `evidence/qa/LICENCE-GUARD-NEGATIVE-PROBES-20261209.txt`.
The main worktree has `core.autocrlf=true`, so 6f/6g/7 are run in a throwaway
`git -c core.autocrlf=false worktree add --detach <tmp> HEAD` checkout, which is the
faithful equivalent of CI's LF checkout; the CRLF worktree result is an artifact,
as the rejected QA report already documented.

## 5. Residual decisions (not fixed, recorded with rationale)

| id | residual | rationale |
|---|---|---|
| SEC-05 | created files/dirs inherit the process umask (no `0600`/`0700`) | canonical per-user data directory + permissions belong to TASK-I1.1-016; changing it here would invent a location decision outside 005 |
| SEC-06 | snapshot hashed in RAM, single connection blocked during the copy, unbounded retention | performance/retention design belongs to 016/backlog; current desktop DB scale is small, and the safety snapshot is the documented mitigation |
| SEC-07 | absolute paths in error messages / `BackupRecord: Debug` | diagnostics redaction is a 016 logging-boundary concern; no secret/PII is involved |
| SEC-08 | Windows reserved device names pass `BackupId` validation | confusing `DB_BACKUP_FAILED`, not a traversal; rejecting them is a 016 input-validation nicety |
| SEC-09 | snapshot checksum is integrity, not authenticity | threat model (same-user writer) and signing belong to 016 diagnostics |
| QA F-003 | CI validates a synthesised plan, not on-disk plans | repo-wide pre-existing guard gap (documented in the plan itself), not introduced or owned by 005 |
| QA F-004 | unknown schema version errors without writing the marker | nothing is mutated before the early return, so there is no half state; `migrate` keeps failing closed on every call, and marking a possibly-downgradable database unstartable would be a stronger action than the evidence justifies |
| CR-005-011 | no independent "registered value" for a first application | the loader's own hash is the registration; the ledger check protects every later run and `editing_an_applied_migration_is_rejected` proves it. Adding a manifest accessor is a design change, not a fix |
| CR-005-013 | G-CLIENT evidence | recorded here and in `evidence/verifier/CLIENT-VERIFY-…` as `gate_status: DEFERRED_TO_TASK-I1.1-016`, never PASS; backfill is mandatory at 016's Head SHA |

Named deferrals already accepted by the maintainer: QA TC-105 is formally
`DEFERRED` to `TASK-I1.1-016` (PCR-I1.1-005-001 / A′), and TC-106 is a process
obligation that no unit test can represent.

## 6. Documentation manifests

This fix adds seven curated docs files (this log, four archived reports, the QA
summary JSON and the licence-probe log). `docs/SHA256SUMS.txt` and
`docs/FILE_INDEX.txt` were regenerated from blob bytes
(`git cat-file blob :<path>`, never the CRLF working copy): `File count` 261 =
261 SHA-256 lines = 261 index paths. The two manifest files are not self-listed,
consistent with the existing convention.

---

## 7. Round 2 — independent re-verification of `038630f`

The rejected head `a572853` was fixed at `038630f1d43b5e073e2c4130be30b3f1769041ee`
(this PR's current head). Three independent reviewers re-ran their gates on that
SHA. Their verdicts, quoted from the reports archived beside this log:

| Gate | Verdict | Round-2 report | Reviewer role |
|---|---|---|---|
| G-CR | **APPROVE** | `reviews/REVIEW-CR2-I1.1-005-20261208T171146Z.md` | code_reviewer |
| G-AUTO, G-INT | **PASS** | `qa/QA2-I1.1-005-20261208T170855Z.md` + `qa/QA2-I1.1-005-20261208T170855Z.summary.json` | qa_verifier |
| G-SEC | **PASS_WITH_NON_BLOCKING_RESIDUAL** | `security/SEC2-I1.1-005-20261208T171019Z.md` | security reviewer |
| G-CLIENT | **DEFERRED_TO_TASK-I1.1-016** | `verifier/CLIENT-VERIFY-I1.1-005-20261208T164820Z.md` | client_operation_verifier |

G-CLIENT was **not run**: A' (PCR-I1.1-005-001) defers
`CLIENT-TASK-I1.1-005-01` and `-02` to TASK-I1.1-016's Head SHA, where the
Diagnostics DB block and `db.*` commands first exist. It is never a PASS for
this task; the backfill obligation and the revert trigger are recorded in
`GATE-DECISIONS.md` and `result.json`.

### 7.1 CR round-2 findings (new at `038630f`)

No new BLOCKER and no new MAJOR: five MINOR and six NIT. None blocks the merge;
all are accepted as non-blocking residuals and none is deferred to 016 — they
are hardening of 005's own tests, messages and docs, owned by the backlog.

| ID | Severity | Finding (short) | Disposition |
|---|---|---|---|
| N-1 | MINOR | populated-DB auto-restore test cannot distinguish a real restore from a no-op | accepted, backlog |
| N-2 | MINOR | restore post-check rollback test cannot distinguish a rollback from a no-op | accepted, backlog |
| N-3 | MINOR | two new safety controls (restore un-marks; migrate refuses a marked handle) have no failing test | accepted, backlog |
| N-4 | MINOR | `without_foreign_key_pragmas` can silently drop statements sharing the PRAGMA's line | accepted, backlog |
| N-5 | MINOR | licence-guard hardening has no automated negative test (the one-shot probe log is not CI) | accepted, backlog |
| N-6 | NIT | recovery message contradicts itself on the populated path | accepted, backlog |
| N-7 | NIT | fresh-DB test's message assertion is still non-discriminating | accepted, backlog |
| N-8 | NIT | unresolved intra-doc link `BackupStore::restore` in `Db::open` (`cargo doc` only) | accepted, backlog |
| N-9 | NIT | `DbErrorCode::RestoreFailed` doc is broader than the actual code paths | accepted, backlog |
| N-10 | NIT | `reset_to_empty` test does not assert the object kinds it seeds | accepted, backlog |
| N-11 | NIT | claims in this log (§3) are stronger than the assertions they cite | accepted, backlog |

CR-005-004 remains `PARTIALLY_CLOSED` (the guard behaves correctly — 8/8
adversarial cases — but its negative tests are still not automated; tracked as
N-5). CR-005-011 remains `OPEN` as an accepted NIT. All 17 other round-1
findings are CLOSED.

### 7.2 SEC round-2 findings

| ID | Severity | Finding (short) | Disposition |
|---|---|---|---|
| SEC-R2-01 | MINOR | the "exactly seven local members" check is a name set, so a Cargo-resolved path package can reuse a member name and pass | accepted non-blocking; backlog (guard hardening) |
| SEC-R2-02 | NIT | `restore`'s post-copy `schema_version()` read can return without rollback or marker (pre-existing; doc overstates the guarantee) | accepted non-blocking; **TASK-I1.1-016** (restore is consumed by Diagnostics) |

Round-1 MAJORs SEC-01 and SEC-03 are CLOSED.

### 7.3 QA round-2 residuals

F-001 and F-002 are CLOSED and mutation-verified. Still open and accepted:
F-003 (Low, no automated guard over on-disk plan files — pre-existing, backlog),
F-004 (Low, unknown-schema-version early return writes no marker — fail-closed
depends on the caller passing the expected version, owned by **TASK-I1.1-016**),
F-005 (Low, the populated-recovery test is not load-bearing against a no-op
restore — backlog).

### 7.4 Documentation manifests after this write-back

This round-2 write-back adds six curated docs files (the three archived report
files with their QA summary JSON, `result.json` and `GATE-DECISIONS.md`) and
modifies this log. `docs/SHA256SUMS.txt` and `docs/FILE_INDEX.txt` were rebuilt
from blob bytes (`git cat-file blob :<path>`, never the CRLF working copy):
`File count` 267 = 267 SHA-256 lines = 267 index paths, and
`sha256sum -c` exits 0 in a throwaway LF worktree.

## 8. Post-completion correction - DEF-I1.1-005-001 (2026-12-09)

TASK-I1.1-005 was completed after PR #70 merged. The independent CR of
TASK-I1.1-016 (`CR-I1.1-016-20261208T181057Z`, finding M-6) then registered that
this task's restore path does not implement its stated guarantee for every
mid-copy failure. This section is an additive correction; it changes no verdict
above and no task state.

- The section "CR-005-006 - a failed restore post-check rolls back" above describes
  only the post-copy **version-mismatch** case. The completion evidence (and the
  `DbErrorCode::RestoreFailed` doc comment) therefore overstated the guarantee:
  pre-fix `BackupStore::restore` returned early via `copied?` (`backup.rs:410`) and
  via `let observed = db.schema_version()?;` (`:412`) **before** any rollback or
  marker, and `set_foreign_keys`/`clear_unstartable` errors (`:460-461`) had the
  same shape. A failure after the copy had replaced the live database could be
  returned with the live database replaced and not marked unstartable.
- Round-2 security review `SEC-R2-02` already recorded the concrete
  `schema_version()` read-error hole and recommended mapping it to the
  rollback/unstartable path; QA `F-004` is the related unknown-version early
  return. They were recorded as non-blocking residuals, not as a corrected
  guarantee.
- `DEF-I1.1-005-001` fixes this: every post-copy failure now routes through a
  `fail_closed` helper that re-applies the automatic pre-restore safety snapshot
  and proves its version, or writes the `.unstartable` marker with
  `DB_RESTORE_FAILED`. The regression test
  `a_restore_that_fails_after_replacing_the_live_database_rolls_back` fails against
  the base code (exit 101) and passes with the fix. Full record:
  `evidence/defects/DEF-I1.1-005-001.md`.
- `docs/tasks/tasks.yaml`, the task card and all status/claim fields are untouched;
  new gate verdicts for this post-completion fix must be issued by the responsible
  reviewers/QA, not inferred from this log.
