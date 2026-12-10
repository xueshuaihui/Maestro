# TASK-I1.1-016 — Implementation Note (WP-A…WP-E)

> **Role:** Implementer (desktop-adapter / frontend / backend implementer roles).
> This note is **not** a gate verdict. Every statement below is
> `HARNESS_OBSERVED`; G-CR, G-AUTO, G-INT, G-CLIENT, G-E2E and G-SEC are produced
> by the independent roles of WP-F on the final PR head SHA. Do not read any line
> here as PASS.
>
> **This is the fix-round revision.** It corrects the false claims that
> `CR-I1.1-016-20261208T181057Z` found in the first revision and records the
> finding fixes. The first-revision note described head `e99a76e`; this revision
> describes the new head produced by the fix commit.

## Identity

| Item | Value |
|---|---|
| Task | `TASK-I1.1-016` — Desktop/DB Diagnostics wiring and command contract |
| Branch | `feature/TASK-I1.1-016/claim-i1.1-016-27e486fb-b587-4b51-a073-8723d4b3c434` |
| Base | `1bb58d2648b8027211aa09ad58378acea6a411df` (= origin/main at claim) |
| Rejected head | `e99a76e7da604012959697d3a6122d843e81dc85` (CR CHANGES_REQUESTED) |
| Frozen plan | `docs/iterations/i1.1/TASK-I1.1-016/TASK-EXECUTION-PLAN.yaml` |
| Contract delta | 1.4.0 (commands/events) + 1.2.0 (ipc title) → **1.5.0** across all four carriers (unchanged by the fix round) |

## Fix-round findings (what changed after `e99a76e`)

| Finding | Severity | Status | Where |
|---|---|---|---|
| `B-1` / `QA-01` — hardcoded `db_state: "NOT_CONFIGURED"` in the desktop status path | BLOCKER | **FIXED** | `client.rs` `absent()`/`from_publication()`/`from_ipc()` now report `ERROR`; tests in `client::tests` |
| `M-1` / `SEC-03(b)` — restore error audit dropped the binding fields | MAJOR | **FIXED** | `db.rs` `finish_error(..., audit)` + restore-specific audit lines; test `tc043_restore_error_audit_line_carries_every_bound_field` |
| `SEC-03(a)` — hardcoded `correlation_id="idempotency"` on a ledger-write failure | MAJOR | **FIXED** | `db.rs` `write_idempotency`/`idempotency_finish` take the real cid; test `tc043_a_failed_idempotency_write_uses_the_operation_correlation_id` |
| `SEC-03(c)` — Tauri `confirm` rejection emitted no stdout line | MINOR | **FIXED** | `lib.rs` `restore_confirm_rejection_log_line`; test |
| `M-2` / `QA-03` — auto-refresh clobbered the raw mutation result; paths not displayed | MAJOR | **FIXED** | `App.tsx` keeps `dbResult` + a typed `dbLast` projection and a separate `dbStatusJson`; `DiagnosticsPage.tsx` renders the fields/paths |
| `M-3` / `QA-02` — ACL guard did not read `invoke_handler`, eighth-command negative tautological | MAJOR | **FIXED** | `lib.rs` `acl_tests` parses `generate_handler![...]` + `#[command(rename)]`, asserts exactly seven, and rejects a mutated eighth handler |
| `M-4` — missing daemon-unreachable / stale-processing / in-flight / session-only tests | MAJOR | **FIXED** | `client::tests`, `db::tests`, `tests` (see TC table) |
| `M-5` — false claims in this note | MAJOR | **FIXED** | this document |
| `M-6` — upstream 005 mid-copy restore window | MAJOR | **REGISTERED** | `DEF-I1.1-005-001` in `evidence/DEFECTS.md`; out of 016 scope, no closed-window claim |
| `CR m-1` — "only three command-layer codes" was false | MINOR | FIXED | `docs/10` and the `$defs/Error` description now name the pre-existing `IPC_ERROR` / `RESOURCE_BUSY` too |
| `CR m-2` — `db.getStatus` side effects | MINOR | **PARTIALLY FIXED / documented** | `list_backups` no longer creates `backups/`; opening an existing DB may still touch `-wal`/`-shm`, documented |
| `CR m-3` — snapshots embed the in-flight `processing` row | MINOR | ACCEPTED | same root cause as `SEC-01`; see `GATE-DECISIONS.md` |
| `CR m-4` — lock/dependency wording | MINOR | FIXED | corrected in this note |
| `CR m-5` — stale "Injection Armed" | MINOR | FIXED | `App.tsx` clears the arm on failure too |
| `CR m-6` — `Confirm Restore` not disabled while busy | MINOR | FIXED | `DiagnosticsPage.tsx` uses `dbBusy` |
| `CR n-1` — over-indented new `$defs` | NIT | FIXED | re-indented to the file's 4-space style |
| `CR n-2` — one `Create / Migrate` button | NIT | ACCEPTED | matches `docs/24` and the frozen scenario; frozen plan wording left alone |
| `CR n-3` — backup `bytes` parser required ≥1 | NIT | FIXED | `asDbBackupInfo` uses the non-negative parser, matching `minimum: 0` |
| `CR n-4` — first migrate log only showed the post-state scope | NIT | FIXED | audit line now also carries `idempotency_scope_start=session_only` |
| `CR n-5` — Applied/Waived show counts | NIT | ACCEPTED | scenario does not require lists |

## WP-A-CONTRACT-1.5.0 (additive-only)

- `contracts/commands.yaml`: four methods appended at the end of `commands`
  (`db.getStatus` read-only; `db.migrate` / `db.backup` / `db.restore` mutating
  with `idempotency_required: true`). No existing entry was edited, removed or
  reordered. `contract_version` 1.4.0 → 1.5.0.
- `contracts/ipc.schema.json`: eight new `$defs`
  (`DbGetStatusRequest/Result`, `DbMigrateRequest/Result`,
  `DbBackupRequest/Result`, `DbRestoreRequest/Result`), all
  `additionalProperties: false`. `DbRestoreRequest.confirm` is `const: true`,
  required together with `idempotency_key`, `backup_id`, `expected_version`.
  `DbMigrateRequest.failure_injection` is `["none","broken_initial"]`.
  `$defs` 232 → 240; title 1.2.0 → 1.5.0. The only touch to an existing `$def`
  is the `description` on `Error` (additive text only; the fix round extended it
  to name the pre-existing `IPC_ERROR`/`RESOURCE_BUSY` codes). No field, type or
  validation for any existing method changed, and **no version bump was needed
  for the description-only edit**; all four carriers remain `1.5.0`.
- `contracts/events.yaml`: `contract_version` 1.4.0 → 1.5.0; **zero** new events
  (AC-03 audit is `correlation_id` + stdout, as the plan freezes).
- `src-tauri/desktop/src/lib.rs`: build-identity assertion 1.2.0 → 1.5.0, in the
  same commit as the contract files, so `build.rs`'s title-derived
  `MAESTRO_CONTRACT_VERSION`, the assertion and the UI value cannot drift.
- `tests/test_document_contracts.py`: existing checks preserved; added
  (a) equality of `commands.contract_version`, `events.contract_version` and the
  ipc title suffix, (b) for every mutating command,
  `idempotency_required: true` **and** `idempotency_key` in the request `$def`'s
  `required` list.

## WP-B-RUST-IPC

- `src-tauri/desktop/Cargo.toml`: local path dependency
  `maestro-infrastructure = { path = "../crates/maestro-infrastructure" }`.
  **Dependency delta, stated precisely:** the base desktop lock had none of the
  005 graph. This PR's `src-tauri/desktop/Cargo.lock` gains the in-repo path crate
  `maestro-infrastructure` plus **11 crates.io packages** — `block-buffer`,
  `cpufeatures`, `crypto-common`, `digest`, `fallible-iterator`,
  `fallible-streaming-iterator`, `generic-array`, `libsqlite3-sys`, `rusqlite`,
  `sha2` and `vcpkg` — each at a version **already pinned in the root
  `src-tauri/Cargo.lock`**, with **no existing version changed and no removal**.
  The root workspace lock is byte-identical to base. `sha2 = "0.10"` is declared
  directly for the idempotency hashes and resolves to `0.10.9`; it is not a new
  version in either lock.
- `src-tauri/desktop/src/db.rs` (new): the real `DbRuntime`.
  - DB root = parent of `--runtime-dir` (015's per-user app data directory),
    overridable with `--db-dir` for tests. Layout: `maestro.db`, `backups/`,
    `migrations/`, `diagnostics/failure-injection.db`,
    `diagnostics/migrations/0001_initial.sql`.
  - Migrations are `include_str!`-embedded from the repository `migrations/`
    and written byte-for-byte to app data on first use; `tauri.conf.json` bundle
    resources are untouched.
  - `db.getStatus` enumerates backups through the public 005 seam only: the
    directory is scanned, the candidate id is accepted only when
    `snapshot_path` round-trips to the exact file, and metadata comes from
    `BackupStore::load`. `applied_migrations` / `waived_migrations` are a
    read-only projection of 005's ledger (the runner remains the authority; a
    test compares the projection with the real `MigrationReport`).
  - `db.migrate` runs `MigrationRunner::new(...).with_backups(...)`;
    `db.backup` runs `BackupStore::create`; `db.restore` runs
    `BackupStore::restore`.
  - `db.getStatus` is declared read-only. `list_backups` no longer creates
    `backups/` when it is absent; opening an existing database through 005 may
    still produce `-wal`/`-shm` files, which is inherent to opening SQLite and is
    documented here rather than claimed away.
  - `system.getStatus` `db_state` is `probe_state()`: `NOT_INITIALIZED` /
    `READY` / `MIGRATION_REQUIRED` / `UNSTARTABLE` / `ERROR`.
- `src-tauri/desktop/src/daemon.rs`: `DbRuntime` created once per daemon
  process; `recover_stale_processing()` runs at daemon start; four new JSON-RPC
  methods validated strictly (undeclared fields, missing/empty keys, bad enum
  values and `confirm != true` are `IPC_INVALID_ARGUMENT` with no side effect).
  Audit lines carry `command`, `outcome`, `correlation_id` and the
  operation-specific fields.
- `src-tauri/desktop/src/client.rs`: `call_with_budget` plus
  `call_if_running`; 800 ms remains the health-probe budget, `db.*` uses the
  30 s `MUTATION_TIMEOUT_MS`. No daemon is spawned by a DB command; an absent
  daemon returns `DAEMON_UNAVAILABLE`.
  **No fabricated DB state (B-1):** when no live probe is possible — no
  publication, a stale/stopped publication, a protocol error, or a result that
  omits the field — `db_state` is the contract's `ERROR`. `NOT_CONFIGURED` is no
  longer produced anywhere in the crate or the front end (the only remaining
  occurrences are comments and a front-end test that asserts the parser rejects
  it).
- `src-tauri/desktop/src/lib.rs`: `db_get_status` / `db_migrate` / `db_backup`
  / `db_restore` Tauri commands, `rename_all = "snake_case"`. **Argument
  typing, stated precisely:** each field is `Option<T>` so a **missing or
  `null`** field is rejected by the command body with the stable
  `IPC_INVALID_ARGUMENT`; a **non-null wrong type** (e.g. a number for
  `idempotency_key`) is rejected earlier by Tauri's argument deserializer with a
  framework error, not the stable code. Results are deserialized into the strict
  contract structs before reaching the UI. The Tauri `db.restore` path rejects
  `confirm != true` before the daemon and emits its own audit line.

## WP-D-IDEMPOTENCY-RESTORE

- Persistent store = existing `contracts/schema.sql` `command_idempotency` table
  (schema untouched). Stored key =
  `{method}|{target_scope}|{client_key}`; `target_scope` = first 16 hex chars of
  SHA-256 over the lexically normalised database path (stable before/after the
  file exists) for migrate/backup, and `backup_id` for restore.
  `request_hash` = SHA-256 over canonical JSON params minus `idempotency_key`.
- Same key + same hash → recorded result replayed with `state=IDEMPOTENT_REPLAY`,
  `replayed=true`, a fresh `correlation_id`, and
  `outcome=idempotent_replay` in the daemon log; no second side effect. The
  replayed payload is the recorded result verbatim (only state/replayed/cid are
  updated). Same key + different hash → `IDEMPOTENCY_CONFLICT`
  (`retryable=false`). An in-flight `processing` row younger than 10 minutes →
  `IDEMPOTENCY_CONFLICT` (`retryable=true`); at daemon start, older `processing`
  rows become `unknown` and are retried.
- Before the first migration the table cannot exist (pre-creating it would
  defeat 005's fresh-database detection), so the first `db.migrate` uses
  process-local idempotency and reports `idempotency_scope=session_only`; after
  the first successful migration it is written to the persistent table and
  reported as `persistent`. The success audit line records both the start and end
  scope (`idempotency_scope_start=`), so a session-only begin is auditable.
- `db.restore` server-side chain, in order: `confirm === true`; non-empty
  `idempotency_key`; non-empty `expected_version`; `BackupId::new` charset /
  traversal check; load the snapshot; `expected_version` must equal the
  snapshot metadata's `schema_version`; idempotency replay/conflict; then 005's
  restore (which takes the safety snapshot first). The command asserts the
  returned `pre_restore` snapshot exists on disk.
- **Audit (M-1/SEC-03):** *every* `db.restore` line — success and error — carries
  `backup_id`, `expected_version`, `pre_restore_backup_id` (rendered `-` until a
  snapshot exists) and the operation `correlation_id`, plus the stable error code
  on failures. Caller-supplied ids are control-character-sanitised so they cannot
  forge a second audit line. A ledger-write failure is audited with the real
  operation cid (no more literal `correlation_id="idempotency"`).
- Mutating DB operations are serialised by a `try_lock` gate; a concurrent
  second mutation gets `RESOURCE_BUSY` (`retryable=true`) instead of
  interleaving two restores.

## WP-C-FRONTEND-DB

- `src/src/shared/api/ipc.ts`: `ALLOWED_COMMANDS` exactly seven; strict
  `asDbStatus` / `asDbMigrateResult` / `asDbBackupResult` /
  `asDbRestoreResult` (wrong types, bad enums, bad counts and short correlation
  ids throw `IpcContractError`, no defaulting); `IpcClient.getDbStatus`,
  `migrateDb`, `backupDb`, `restoreDb`; `newIdempotencyKey()` = `op-<uuid>`.
  `backups[].bytes` is parsed as a non-negative integer to match the schema's
  `minimum: 0`. The restore facade refuses `confirm !== true`, an empty backup id
  or an empty expected version before any transport call.
- `src/src/app/App.tsx`: owns all DB IPC (the page never invokes); holds DB
  status, **a separate raw mutation result and its typed projection**, the last
  status snapshot, error, last idempotency key, replay flag and injection-armed
  flag; one key per logical operation, reused only when
  `Reuse last key (replay)` is checked. **M-2 fix:** the automatic
  `db.getStatus` refresh writes only the status snapshot (`dbStatus` +
  `dbStatusJson`); it never overwrites `dbResult`/`dbLast`, and it does not clear
  a mutation error. The injected-migration arm is cleared on success **and**
  failure.
- `src/src/features/diagnostics/DiagnosticsPage.tsx`:
  - `aria-label="Database (diagnostics)"` with the frozen labels (DB State,
    Schema Version, Latest Schema Version, Database File, Unstartable, Backup
    Dir, Backup Count, Applied Migrations, Waived Migrations, Correlation ID),
    buttons `Refresh DB Status` / `Create / Migrate` / `Backup Now` /
    `Restore…`, a backup table with Backup ID / Schema Version / Created At /
    Bytes / SHA-256 / Restore…, the idempotency key display, the
    `Reuse last key (replay)` checkbox, `<pre aria-label="Last DB IPC response">`
    and a `role="status"` + `aria-live="polite"` result line (text + icon).
  - **Last DB response fields (M-2):** a dedicated block renders Result Kind,
    Result State, Result Backup ID, **Result Snapshot Path**, **Result Metadata
    Path**, Result Schema Version, Result Pre-restore Backup ID and Result
    Correlation ID from the mutation projection, plus a separate
    `<pre aria-label="Last DB status snapshot">`. The backup result line also
    contains `snapshot_path`/`metadata_path`, so scenario 01/005-01 step 9 can
    read the snapshot path from the rendered UI.
  - Restore modal: title `Restore database snapshot`; read-only Backup ID /
    Snapshot Schema Version / Expected Version (bound); the fixed warning; the
    `I understand this replaces the current database` checkbox; `Cancel` and
    `Confirm Restore`; Confirm is disabled until checked **and while a DB
    operation runs** (`dbBusy`), and the page cannot call restore otherwise.
    Backups are only selectable from the table.
  - `aria-label="Failure Injection (diagnostics only)"`: read-only Target
    Database (the fixed diagnostics scratch path, never the main DB), Injection
    DB State, Last Injection Code, Unstartable Marker, Injection Migration,
    Failure Kind, Injection Armed; buttons `Inject Failing Migration` (local arm
    only, no IPC), `Run Injected Migrate`, `Refresh Injection Status`.
- `src/src/ipc.test.ts`: all new front-end tests live here (the top-level
  `dist/*.test.js` discovery rule is unchanged); allowlist exactly seven,
  result-parser success/type-error cases, restore confirmation/binding
  rejection before transport, replay parsing, idempotency-key shape,
  correlation-id boundary. Fixtures now use the honest `ERROR` probe sentinel,
  and one test still asserts `asDbStatus` rejects `NOT_CONFIGURED`.

## WP-E-TESTS

Rust tests (`src-tauri/desktop/src/db.rs`, `daemon.rs`, `client.rs`,
`lib.rs`) execute real temporary SQLite files; the schema test reads
`contracts/ipc.schema.json` and validates real result JSON against the four
result `$defs` (and valid/invalid request examples). Front-end tests are in
`src/src/ipc.test.ts`. TC coverage:

| TC | Where | Success path | Failure/conflict path |
|---|---|---|---|
| TC-035 | `db::tests::tc035_*` | fresh migrate to 1.4.0 (applied 3 / waived 1, `schema_meta`, `foreign_key_check` empty); backup file + sha256; restore + real pre-restore snapshot; restore of an unstartable DB; `getStatus` does not create `backups/` | injected broken migration → `DB_MIGRATION_FAILED`, zero tables, marker, main DB unchanged; missing backup; version mismatch; restore without confirm; path traversal |
| TC-043 | `db::tests::tc043_*`, `client::tests`, `daemon::tests::tc043_db_dispatch_*`, `lib.rs`, `ipc.test.ts` | real status/result shapes; `call_if_running` availability mapping | undeclared fields, missing args, `confirm=false`, same-key different-body conflict, **in-flight `processing` conflict (retryable)**, **stale-processing startup recovery**, **`DAEMON_UNAVAILABLE` via `call_if_running` without spawning**, `RESOURCE_BUSY`, short correlation ids, **ledger-write failure carries the operation cid**, **restore error audit fields** |
| TC-105 | `ipc.test.ts` DB facade cases; `client.rs` daemon round trip | payload/result round trip | n/a (client gate is WP-F) |
| TC-106 | `db::tests::tc106_*`, `ipc.test.ts` | same-key replay for migrate/backup/restore | replay must not create a second snapshot / pre-restore snapshot; conflict |
| TC-109 | `db::tests::tc109_*`, `daemon::tests::tc109_*`, `tests/test_client_validation_contracts.py` | probe-derived states; schema conformance; **first-migration session-only failure replay**; **first key replay after the persistent switch** | corrupt DB → `ERROR`; marked DB → `UNSTARTABLE`; daemon result without `db_state` → `ERROR`; mutations with no live daemon → `DAEMON_UNAVAILABLE`; **eighth registered command rejected by the ACL guard** |
| TASK-I1.1-005 backfill | same DB/CLI surface (GUI execution is WP-F) | migrate/backup/replay/cid and injected failure are executable from `Database (diagnostics)` + `Failure Injection (diagnostics only)` | injected failure leaves the scratch DB unstartable; main DB unchanged |

## Five registration points (kept atomic in the Rust commit)

| # | Point | Contract 1.5.0 content | Guard |
|---|---|---|---|
| 1 | `src-tauri/desktop/build.rs` `AppManifest.commands` | 7 commands | `acl_tests` app-manifest parse |
| 2 | `src-tauri/desktop/capabilities/system-ipc.json` | 7 aliases, no wildcard/deny | `acl_tests` exact capability list + **mutation-based eighth-alias negative** |
| 3 | `src-tauri/desktop/permissions/system-ipc.toml` + `permissions/autogenerated/*.toml` | 7 aliases and 7 autogenerated pairs, one file per command | `acl_tests` identifier + `commands.allow` equality |
| 4 | `src-tauri/desktop/src/lib.rs` `invoke_handler` | `system_*` (3) + `db_*` (4) | **`acl_tests` parses the real `generate_handler![...]` list and every `#[command(rename)]`; it asserts exactly the seven and rejects a mutated eighth handler** |
| 5 | `src/src/shared/api/ipc.ts` `ALLOWED_COMMANDS` | exactly 7 | `ipc.test.ts` exact-array assertion (not a subset check) |

The ACL test asserts set/order equality for every point (never a subset check)
and now genuinely covers `invoke_handler`; adding an eighth registered handler or
alias fails it.

## Idempotency scheme (summary)

`command_idempotency` (existing table) ← `{method}|{target_scope}|{client_key}`,
`request_hash` = SHA-256(canonical JSON minus key), `response_json` = full result
or `{code,message,retryable}` error. `processing` rows are written before the
operation; `completed`/`failed` after it. Replay returns the recorded payload
with a new `correlation_id`, `state=IDEMPOTENT_REPLAY`, `replayed=true`. The first
migration is `session_only` because pre-creating the table would make 005's
`has_user_tables()` treat a fresh database as populated; after success the row is
written persistently. A restore replaces the database (and therefore the
idempotency table), so the restore's own completed row is upserted **after** the
replacement; that is what keeps the scenario-03 replay from creating a second
pre-restore snapshot. The accepted `SEC-01` limitation (a pre-restore *other*
key can be replaced by the restore) is recorded in `GATE-DECISIONS.md`.

## Restore safety chain (summary)

UI: row selection only (no path/SQL input) → modal with read-only binding →
checkbox → `Confirm Restore` disabled until checked and while busy. Command layer
(daemon): `confirm === true` → non-empty `idempotency_key`/`expected_version` →
`BackupId::new` → `load()` (checksum verified by 005) → `expected_version ==
metadata.schema_version` → idempotency check → `BackupStore::restore` (005 takes
`pre_restore` first) → assert `pre_restore` snapshot exists → upsert completed
idempotency row → audit line with `backup_id`/`expected_version`/
`pre_restore_backup_id`/`correlation_id`. Version mismatch, missing backup and
missing confirmation produce a stable code and **no** new backup file, and each
writes the same binding audit line with `outcome=error`.

**Upstream caveat (registered, not closed by 016):** 005's `BackupStore::restore`
can return on `copied?`/`schema_version()?` before its rollback branch
(`src-tauri/crates/maestro-infrastructure/src/sqlite/backup.rs:405-412`). 016
cannot fix that path (`src-tauri/crates/**` is outside this card) and does not
claim the mid-copy window is closed. Registered as **`DEF-I1.1-005-001`** in
`evidence/DEFECTS.md`.

## Test commands — observed exit codes

`HARNESS_OBSERVED` on this machine (Windows 11 10.0.26200 x64, Node 26.13.0 /
pnpm 11.28.5, rustc/cargo 1.100.1, Python 3.12.14). Local green is not CI green:
CI pins Node 22.23.4 / pnpm 12.5.1 / rustc 1.98.1.

| Command | Exit | Note |
|---|---|---|
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | 0 | 55 passed, 0 failed (real temp SQLite files) |
| `cargo clippy --manifest-path src-tauri/desktop/Cargo.toml --all-targets -- -D warnings` | 0 | |
| `cargo fmt --check --manifest-path src-tauri/desktop/Cargo.toml` | 0 | |
| `cargo test` (root workspace, `src-tauri`) | 0 | 81 passed across the workspace; no crate under `crates/**` is changed by this task |
| `cargo clippy --all-targets -- -D warnings` (root workspace) | 0 | |
| `cargo fmt --check` (root workspace) | 0 | |
| `pnpm --dir src test` | 0 | 44 top-level node tests + 32 component tests, 0 failed |
| `pnpm --dir src run typecheck` | 0 | |
| `pnpm --dir src run lint` | 0 | |
| `pnpm --dir src run build` | 0 | prerequisite for the desktop crate's `frontendDist` (pre-existing 015 constraint) |
| `python tests/test_document_contracts.py` | 0 | commands=143 events=60 schema_defs=240 |
| `python tests/test_client_validation_contracts.py` | 0 | |
| `python tests/test_doc_encoding.py` | 0 | |
| `python tests/test_task_readiness.py` | 0 | |
| `python tests/test_schema_invariants.py` | 0 | |
| `python tests/test_i2_contracts.py` | 0 | |
| `python scripts/lint_sql.py` | 0 | |
| `python scripts/check_licenses.py` | 0 | Rust: 7 local members, 21 pinned third-party |
| `cd docs && sha256sum -c SHA256SUMS.txt` | 0 | run in an extracted LF tree (the worktree is CRLF): all entries `OK` |
| `python scripts/ci_plan_sync.py` | 0 | LF worktree at the fix head (the CRLF worktree is a documented artefact) |

## Known limitations / plan deviations

1. **`db.restore` replaces the idempotency table.** Idempotency rows recorded
   after the restored snapshot are lost with the database content (restore
   semantics). The restore's own row is re-inserted after the replacement so the
   same-key replay guarantee holds for the operation that just ran; a different
   operation's pre-restore key can legitimately be re-executed after a restore
   (`SEC-01`, accepted in `GATE-DECISIONS.md`).
2. **First-migration idempotency is `session_only`.** The plan forbids
   pre-creating `command_idempotency` before the first migration (005's fresh
   detection). The status result and the log say `session_only`; after the first
   success it becomes `persistent`. Both a session-only failure replay and the
   first key's replay after the switch are tested.
3. **Tauri argument deserialization drops undeclared top-level fields.** The
   daemon dispatch rejects undeclared fields, and the facade only ever builds
   the contract payload, but a direct `invoke` with an extra field would have it
   dropped before the daemon sees it. There is no way to reject it at the Tauri
   command boundary without a raw-body command, which would be a new pattern.
4. **`db.getStatus` may touch SQLite side files.** It is declared read-only and
   no longer creates `backups/`, but opening an existing database through 005 may
   produce `-wal`/`-shm` files. Recorded rather than claimed away.
5. **`cargo fmt` touched a pre-existing 015 line.** `src-tauri/desktop/src/runtime.rs:81`
   (one `let` chain) was not rustfmt-clean under the local 1.100.1; the plan's
   `cargo fmt --check` gate required the reformat. No behaviour change.
6. **macOS is `NOT_TESTED`.** No macOS host/runner; this task does not touch
   macOS build inputs (`tauri.conf.json` unchanged) and the change is
   path-neutral, but no macOS build/GUI result is claimed.
7. **Local toolchain differs from CI pins.** Local Node/pnpm/rustc are newer
   than the pinned CI versions; local exit codes here do not prove CI green.
8. **Desktop crate tests need the front-end bundle (`src/dist/web`).**
   `tauri::generate_context!()` resolves `frontendDist` at compile time, so on a
   fresh checkout `pnpm --dir src run build` must run before
   `cargo test --manifest-path src-tauri/desktop/Cargo.toml`. This is the
   pre-existing 015 constraint (its QA matrix also runs `pnpm build`);
   `tauri.conf.json` is unchanged by this task.
9. **`SEC-05` status cost / retention.** `db.getStatus` still re-hashes every
   snapshot through 005's only public `load()` seam (O(total backup bytes)); 005
   has no metadata-only `list()`, and parsing the private `.meta` format is
   forbidden by the plan. Retention is an explicit non-goal. Accepted, with a
   follow-up in `GATE-DECISIONS.md`.
10. **Doc-encoding guard now knows the SQLite payload suffixes.** The archival
    client round ships real `*.db`, `*.db-wal` and `*.db-shm` snapshot files.
    `tests/test_doc_encoding.py` therefore adds those three suffixes to its
    existing "binary payload explicitly shipped by this repo" exclusion list
    (`EXCLUDED_SUFFIXES`, same mechanism already used for PNG/icons), so the
    UTF-8 guard still checks every authored text file. No other guard is
    relaxed.

## What this note does NOT claim

No gate result. The client verifier (WP-F) must build the client from the final
PR head SHA, install it, and run the five frozen scenarios
(`CLIENT-TASK-I1.1-016-01/02/03` and the 005 backfill
`CLIENT-TASK-I1.1-005-01/02`) before 005's G-CLIENT can be recorded PASS. The
pre-fix client round is archived only as superseded evidence. No claim is made
that `DEF-I1.1-005-001` is fixed.

## Attempt 3 — QA2-01 line-ending portability fix

**QA2-01 (BLOCKER, test portability only).**
`acl_tests::capabilities_allow_only_the_seven_registered_commands` mutated the
`src/lib.rs` fixture with the `\n`-only pattern
`"            db_restore\n        ]"`. On a Windows checkout with
`core.autocrlf=true` that file is stored with CRLF endings (988 CRLF, 0 bare
LF), so `str::replace` matched nothing, `widened_handlers == lib_rs`, and the
self-check `assert_ne!` panicked (`src/lib.rs:971` at head `0c1921c`). The
default Windows worktree therefore saw 54 pass / 1 fail (exit 101), while CI
never builds this desktop workspace. This was never a production defect.

**Fix (commit `2482823`).** In the test only, `src/lib.rs` is normalised once
(`let lib_rs = lib_rs.replace("\r\n", "\n");`) before the existing fixture
mutations run, so the `\n` patterns are checkout-independent. The guard is
unchanged and still load-bearing: registering a real eighth handler plus its
`#[command]` attribute still turns the test red (mutation re-proof below). No
assertion was weakened, deleted, gated or marked `#[ignore]`; production code,
contract version and dependencies are untouched.

**Same-class sweep.** This was the only affected fixture mutation. The other
source-reading fixtures in the touched files parse JSON
(`contracts/ipc.schema.json`), bracket-marked arrays
(`capabilities/system-ipc.json`, `build.rs`, `permissions/system-ipc.toml`,
`permissions/autogenerated/*.toml`) or build their own strings (`db.rs`
audit-line tests): no `\n`-only replacement and no hard-coded line numbers.

**Commands (`HARNESS_OBSERVED`, worktree `maestro-impl-016`, head `2482823`).**

| Command | Exit | Note |
|---|---|---|
| `pnpm --dir src run build` | 0 | prerequisite for `generate_context!` |
| `cargo fmt --check --manifest-path src-tauri/desktop/Cargo.toml` | 0 | |
| `cargo clippy --manifest-path src-tauri/desktop/Cargo.toml --all-targets -- -D warnings` | 0 | local GNU host needs `windres` (`C:/msys64/mingw64/bin`) on `PATH` |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml` — default worktree (CRLF fixture: 988 CRLF / 0 bare LF) | 0 | 55 passed, 0 failed (was 54 passed / 1 failed) |
| same `cargo test` in a throwaway `git -c core.autocrlf=false worktree add --detach` at `2482823` (LF fixture: 0 CRLF / 988 LF) | 0 | 55 passed, 0 failed; throwaway worktree removed afterwards |
| `cargo test ... --lib acl_tests::capabilities_allow_only_the_seven_registered_commands` after the scratch mutation | 101 | FAILED at `src/lib.rs:969` (`registered_command_names(...).expect(...)`) — guard still load-bearing |
| same single test after `git checkout -- src-tauri/desktop/src/lib.rs` | 0 | 1 passed |

The scratch mutation appended `db_extra` to `tauri::generate_handler![...]` and
added `#[tauri::command(rename = "db.extra", rename_all = "snake_case")] async fn
db_extra() {}`. `git status --porcelain` was empty again after the restore.

Production behaviour is unchanged: the diff touches only the `acl_tests` test
module in `src-tauri/desktop/src/lib.rs` (5 added lines, comments included).
