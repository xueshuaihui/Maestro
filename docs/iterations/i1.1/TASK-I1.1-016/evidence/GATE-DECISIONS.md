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

