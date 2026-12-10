# TASK-I1.1-016 — Gate-owner decisions and accepted residuals

> This file records decisions the **gate owner** is entitled to make, so they are
> not re-litigated by later reviewers. It is evidence, not a gate verdict; the
> six gates are produced by the independent roles of WP-F on the final PR head.

## Decision D-1 — daemon auto-start after a client relaunch is ACCEPTED

The client pre-round (`evidence/verifier/round-20261208T175838Z/`) recorded that
after every graceful client close `daemon.json` is `stopped: true`, so a
relaunched client shows `DISCONNECTED (shutdown_completed)` until the operator
uses the in-app **Start / Reconnect Daemon** control (and then **Refresh DB
Status**). The verifier asked whether the frozen restart steps must be read as
"the daemon auto-starts after relaunch".

**Ruling:** No. TASK-I1.1-016's frozen plan explicitly excludes the 003/017
supervisor / single-instance semantics (`TASK-EXECUTION-PLAN.yaml`, WP-B non-goals,
risk list; and the restart steps only say "relaunch and record the main DB
state"). The safety property the scenarios exist to prove — *the client does not
come up half-usable after a restart* — was verified through the real in-app
Start/Reconnect + Refresh DB Status controls on the real installed client. The
restart scenarios are therefore **PASS** under this reading; automatic daemon
startup is **out of scope**, not silently skipped.

This ruling does not weaken any DB assertion: after reconnect the main database
was `READY` / `1.4.0` / 60 tables and the injection scratch database stayed
`UNSTARTABLE` with its marker, exactly as frozen.

## Decision D-2 — the client pre-round is archival and superseded

`evidence/verifier/round-20261208T175838Z/` was executed on
`e99a76e7da604012959697d3a6122d843e81dc85`, which this fix round replaces. It is
copied here byte-identically only as archival evidence (its `SUMMARY.md` and
`run-metadata.json` `known_observations` are preserved verbatim). It is a
**pre-round superseded by the post-fix round**; the authoritative G-CLIENT round
must be re-run on the new head SHA. `scripts/__pycache__/*.pyc` are present in
the source directory but are git-ignored (`**/__pycache__/`), so they are not
tracked.

## Decision D-3 — accepted residuals (do not re-open)

| Residual | Why it is accepted | Follow-up |
|---|---|---|
| `SEC-01` — restore rewinds the in-DB idempotency ledger, so a pre-restore key can execute again | `command_idempotency` lives in the database that restore replaces; reusing the 005 table is a frozen decision and moving/re-seeding the ledger is a design change, not a 016 fix. No data loss; confirmation cannot be bypassed by replay (verified). | Registered follow-up (ledger outside the restored DB or re-seed processing rows after restore). |
| `SEC-02` — a same-user process can pre-seed `<app data>/migrations/` before the first migration | Requires write access to the per-user app-data directory, where such a process could replace `maestro.db` directly. Outside the IPC threat model; no IPC parameter reaches a path or SQL. | Documented trust boundary. |
| `SEC-04` — the desktop workspace `Cargo.lock` is not read by `scripts/check_licenses.py` | The root workspace lock is byte-identical to base; the desktop lock only adds the in-repo path crate plus 11 versions already pinned and reviewed in the root lock. No new licence or version is introduced. | Follow-up: extend the licence guard to the desktop lock. |
| `SEC-05` — `db.getStatus` is O(total backup bytes); retention is unbounded | 005 exposes no metadata-only `list()`/`ids()`; `load()` (which re-hashes each snapshot) is the only public seam, and the frozen plan forbids parsing the private `.meta` format. Retention/GC is an explicit non-goal. `list_backups` now avoids creating `backups/` when the directory is absent, so the read-only claim holds for the directory side effect. | Follow-up: add `BackupStore::list()`/`ids()` in 005; retention policy. |
| `M-6` / `DEF-I1.1-005-001` — 005's `restore` can return on `copied?`/`schema_version()?` before its rollback branch (`backup.rs:405-412`) | Registered upstream defect, **out of TASK-I1.1-016 scope**: the card forbids touching `src-tauri/crates/**`. 016 provides its own guarantees (server-side confirm, `BackupId` validation, version binding before replacement, asserted pre-restore snapshot, audit) but does **not** claim the mid-copy window is closed. | 005 PCR/fix + a 005 mid-copy failure test. |
| `m-3` — a snapshot can embed the in-flight `processing` idempotency row | Same root cause as `SEC-01` (begin-before-snapshot ordering). Reordering it would change the in-flight semantics the plan freezes; not fixed in 016. | Covered by the SEC-01 follow-up. |
| `n-2` — the plan's WP-C bullet lists "Create / Migrate" as two labels while the implementation has one button | The implementation matches `docs/24` and the frozen scenario step ("点击 Create / Migrate"), which use one control. Changing a frozen plan sentence from the implementer side is not appropriate. | Planner wording clarification for a future revision. |
| `n-5` — Applied/Waived Migrations display counts, not the full lists | The frozen scenario does not require the lists; the counts come from the real ledger projection. | Optional display enhancement. |
| macOS `NOT_TESTED` | No macOS host/runner. 016 does not touch macOS packaging inputs or OS-specific code, but no macOS build/GUI result is claimed. | Unchanged honest limitation. |

## Decision D-4 — remaining QA/SEC informational items, disposition

These are INFO-level observations from `QA-I1.1-016-20261208T181246Z` and
`SEC-I1.1-016-20261208T182348Z`. None blocks a gate; each is either fixed or left
with a reason.

| Item | Disposition | Reason |
|---|---|---|
| `QA-03` — front-end DB fixtures are hand-written contract-shaped objects, not captured daemon payloads | **Left (provenance note)**, fixtures corrected to the honest `ERROR` sentinel | Facade unit tests are not a substitute for real-client evidence; real payload conformance is covered by the Rust schema test (mutation-proven) and by G-CLIENT. The frozen plan allocates real payload proof to G-CLIENT, not to `ipc.test.ts`. |
| `QA-04` — CI's six jobs do not run the desktop crate, `pnpm run lint`, `test_i2_contracts.py`, or a cold build | **Left (documented)** | The fix round ran all of them locally on the new head (see `IMPLEMENTATION.md` command table); QA re-runs them independently in the new round. CI remains authoritative only for the jobs it executes. |
| `QA-05` — a `core.autocrlf=true` build rewrites `permissions/autogenerated/*.toml` with byte-identical LF content; CRLF checkout gives a false `sha256sum -c`/`ci_plan_sync` red | **Left (environment artifact)** | Proven green in an LF worktree at the fix head: `sha256sum -c` 505/505 OK and `ci_plan_sync` PASS. No file content differs. |
| `SEC-06` — a valid-format unknown `backup_id` returns `DB_BACKUP_NOT_FOUND` after `Db::open_for_restore` has created an empty database/`backups/` | **Left (INFO)** | The side effect is confined to the per-user app-data directory, leaves the state `NOT_INITIALIZED`, and changes no existing data. Reordering `load()` before `open` is a plausible follow-up but not required by the frozen scenarios; recorded rather than silently changed. |
| `SEC-07` — 005 error text can expose app-data paths and SQLite driver text | **Left (accepted diagnostics behaviour)** | The DB/backup paths are contract fields already displayed in dedicated rows, and frozen scenario 02 requires the injected syntax-error text to be visible. No secret/token/PII was found. |

## Decision D-5 — CR3-01 one-line test-fixture scope deviation ACCEPTED

`CR3-I1.1-016-20261209T133851Z` found one MINOR: commit `e47477f` changed a single
line in `src/src/state-machine.test.ts` — the `health()` helper's `db_state` fixture
from the banned `NOT_CONFIGURED` sentinel to `ERROR`. That file is in none of the
card's ten frozen `write_scopes` (the front-end scopes name `features/diagnostics/`,
`shared/api/ipc.ts`, `app/` and `ipc.test.ts`).

**Ruling:** ACCEPTED as non-blocking. The line is test-only, changes no production
behaviour and no contract, and is the necessary collateral of the approved B-1
remediation that deleted `NOT_CONFIGURED` from the production path; leaving the
fixture unchanged would keep asserting a value outside the frozen five-state enum.
Reverting it would produce a new code Head SHA and void four independent gate
reports plus the real-client round, which is not justified by a one-line fixture
correction. Follow-up: extend the 016 card's write scopes with `src/src/*.test.ts`
in a separate documentation-change request if the scope list is ever re-frozen.

## Decision D-6 — expired claim lease, takeover check and upstream defect PR

The 016 claim's `lease_expires_at_utc` was `2026-12-08T19:25:59Z`, i.e. expired while
the controller was interrupted. DOC-045 §"Lease" says expiry only triggers a manual
takeover check and never releases the task automatically. The same controller
identity (`dev-machine-b` / `workstream_orchestrator`, claim epoch 1) resumed the
claim on the maintainer's explicit 2026-12-10 continuation instruction; no second
machine claimed it (remote main still shows the same `claim_id` and epoch). The
lease is refreshed at completion. This is recorded, not silently ignored.

`PR #75` (`fix/DEF-I1.1-005-001`) is a post-completion fix for the upstream 005
restore mid-copy defect registered as M-6 / `DEFECTS.md`. It is deliberately left
OPEN and unmerged while 016 completes: merging it would change the SQLite crate
under 016's verified Head SHA and force another full gate matrix. Its own defect
workflow follows 016; 016 does not claim the mid-copy window is closed.

