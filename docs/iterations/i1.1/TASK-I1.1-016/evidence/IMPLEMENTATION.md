# TASK-I1.1-016 — Implementation Note (WP-A…WP-E)

> **Role:** Implementer (desktop-adapter / frontend / backend implementer roles).
> This note is **not** a gate verdict. Every statement below is
> `HARNESS_OBSERVED`; G-CR, G-AUTO, G-INT, G-CLIENT, G-E2E and G-SEC are produced
> by the independent roles of WP-F on the final PR head SHA. Do not read any line
> here as PASS.

## Identity

| Item | Value |
|---|---|
| Task | `TASK-I1.1-016` — Desktop/DB Diagnostics wiring and command contract |
| Branch | `feature/TASK-I1.1-016/claim-i1.1-016-27e486fb-b587-4b51-a073-8723d4b3c434` |
| Base | `1bb58d2648b8027211aa09ad58378acea6a411df` (= origin/main at claim) |
| Code head before this note | `5f2933a` (contract `da0e086`, backend `c315888`) |
| Frozen plan | `docs/iterations/i1.1/TASK-I1.1-016/TASK-EXECUTION-PLAN.yaml` |
| Contract delta | 1.4.0 (commands/events) + 1.2.0 (ipc title) → **1.5.0** across all four carriers |

## WP-by-WP delivery

### WP-A-CONTRACT-1.5.0 (additive-only)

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
  is an additive `description` on `Error` listing the 005 DB codes and the three
  command-layer codes (no field, type or validation changed).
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

### WP-B-RUST-IPC

- `src-tauri/desktop/Cargo.toml`: local path dependency
  `maestro-infrastructure = { path = "../crates/maestro-infrastructure" }`.
  No registry package is added: the desktop lock already resolved the 005 graph
  (rusqlite 0.43.0, libsqlite3-sys 0.40.0, sha2 0.10.9). `sha2 = "0.10"` is
  declared directly for the idempotency hashes; it is the same 0.10.9 entry the
  path dependency already pins, so the resolved crate set is unchanged.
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
  - `system.getStatus` `db_state` is `probe_state()`: `NOT_INITIALIZED` /
    `READY` / `MIGRATION_REQUIRED` / `UNSTARTABLE` / `ERROR`. `NOT_CONFIGURED`
    is deleted everywhere.
- `src-tauri/desktop/src/daemon.rs`: `DbRuntime` created once per daemon
  process; four new JSON-RPC methods validated strictly (undeclared fields,
  missing/empty keys, bad enum values and `confirm != true` are
  `IPC_INVALID_ARGUMENT` with no side effect). Audit lines carry
  `command`, `outcome`, `correlation_id` and the operation-specific fields.
- `src-tauri/desktop/src/client.rs`: `call_with_budget` plus
  `call_if_running`; 800 ms remains the health-probe budget, `db.*` uses the
  30 s `MUTATION_TIMEOUT_MS`. No daemon is spawned by a DB command; an absent
  daemon returns `DAEMON_UNAVAILABLE`.
- `src-tauri/desktop/src/lib.rs`: `db_get_status` / `db_migrate` / `db_backup`
  / `db_restore` Tauri commands, `rename_all = "snake_case"`. Arguments are
  `Option` so a missing/wrong-typed field yields the stable
  `IPC_INVALID_ARGUMENT` instead of a framework parse error. Results are
  deserialized into the strict contract structs before reaching the UI.

### WP-D-IDEMPOTENCY-RESTORE

- Persistent store = existing `contracts/schema.sql` `command_idempotency` table
  (schema untouched). Stored key =
  `{method}|{target_scope}|{client_key}`; `target_scope` = first 16 hex chars of
  SHA-256 over the lexically normalised database path (stable before/after the
  file exists) for migrate/backup, and `backup_id` for restore.
  `request_hash` = SHA-256 over canonical JSON params minus `idempotency_key`.
- Same key + same hash → recorded result replayed with `state=IDEMPOTENT_REPLAY`,
  `replayed=true`, a fresh `correlation_id`, and
  `outcome=idempotent_replay` in the daemon log; no second side effect.
  Same key + different hash → `IDEMPOTENCY_CONFLICT` (`retryable=false`).
  An in-flight `processing` row younger than 10 minutes →
  `IDEMPOTENCY_CONFLICT` (`retryable=true`); at daemon start, older
  `processing` rows become `unknown` and may be retried.
- Before the first migration the table cannot exist (pre-creating it would
  defeat 005's fresh-database detection), so the first `db.migrate` uses
  process-local idempotency and reports `idempotency_scope=session_only`; after
  the first successful migration it is written to the persistent table and
  reported as `persistent`.
- `db.restore` server-side chain, in order: `confirm === true`; non-empty
  `idempotency_key`; non-empty `expected_version`; `BackupId::new` charset /
  traversal check; load the snapshot; `expected_version` must equal the
  snapshot metadata's `schema_version`; idempotency replay/conflict; then 005's
  restore (which takes the safety snapshot first). The command asserts the
  returned `pre_restore` snapshot exists on disk and logs
  `backup_id` / `expected_version` / `pre_restore_backup_id` / `correlation_id`.
- Mutating DB operations are serialised by a `try_lock` gate; a concurrent
  second mutation gets `RESOURCE_BUSY` (`retryable=true`) instead of
  interleaving two restores.

### WP-C-FRONTEND-DB

- `src/src/shared/api/ipc.ts`: `ALLOWED_COMMANDS` exactly seven; strict
  `asDbStatus` / `asDbMigrateResult` / `asDbBackupResult` /
  `asDbRestoreResult` (wrong types, bad enums, bad counts and short correlation
  ids throw `IpcContractError`, no defaulting); `IpcClient.getDbStatus`,
  `migrateDb`, `backupDb`, `restoreDb`; `newIdempotencyKey()` = `op-<uuid>`.
  The restore facade refuses `confirm !== true`, an empty backup id or an empty
  expected version before any transport call.
- `src/src/app/App.tsx`: owns all DB IPC (the page never invokes); holds DB
  status, last result JSON, last result projection, error, last idempotency key,
  replay flag and injection-armed flag; one key per logical operation, reused
  only when `Reuse last key (replay)` is checked; every mutating success triggers
  a second real `db.getStatus`.
- `src/src/features/diagnostics/DiagnosticsPage.tsx`:
  - `aria-label="Database (diagnostics)"` with the frozen labels (DB State,
    Schema Version, Latest Schema Version, Database File, Unstartable, Backup
    Dir, Backup Count, Applied Migrations, Waived Migrations, Correlation ID),
    buttons `Refresh DB Status` / `Create / Migrate` / `Backup Now` /
    `Restore…`, a backup table with Backup ID / Schema Version / Created At /
    Bytes / SHA-256 / Restore…, the idempotency key display, the
    `Reuse last key (replay)` checkbox, `<pre aria-label="Last DB IPC response">`
    and a `role="status"` + `aria-live="polite"` result line (text + icon).
  - Restore modal: title `Restore database snapshot`; read-only Backup ID /
    Snapshot Schema Version / Expected Version (bound); the fixed warning; the
    `I understand this replaces the current database` checkbox; `Cancel` and
    `Confirm Restore`; Confirm is disabled until checked and the page cannot
    call restore otherwise. Backups are only selectable from the table.
  - `aria-label="Failure Injection (diagnostics only)"`: read-only Target
    Database (the fixed diagnostics scratch path, never the main DB), Injection
    DB State, Last Injection Code, Unstartable Marker, Injection Migration,
    Failure Kind, Injection Armed; buttons `Inject Failing Migration` (local arm
    only, no IPC), `Run Injected Migrate`, `Refresh Injection Status`.
- `src/src/ipc.test.ts`: all new front-end tests live here (the top-level
  `dist/*.test.js` discovery rule is unchanged); allowlist exactly seven,
  result-parser success/type-error cases, restore confirmation/binding
  rejection before transport, replay parsing, idempotency-key shape,
  correlation-id boundary.

### WP-E-TESTS

Rust tests (`src-tauri/desktop/src/db.rs`, `daemon.rs`, `client.rs`,
`lib.rs`) execute real temporary SQLite files; the schema test reads
`contracts/ipc.schema.json` and validates real result JSON against the four
result `$defs` (and valid/invalid request examples). Front-end tests are in
`src/src/ipc.test.ts`. TC coverage is listed in the table below.

| TC | Where | Success path | Failure/conflict path |
|---|---|---|---|
| TC-035 | `db::tests::tc035_*` | fresh migrate to 1.4.0 (applied 3 / waived 1, `schema_meta`, `foreign_key_check` empty); backup file + sha256; restore + real pre-restore snapshot; restore of an unstartable DB | injected broken migration → `DB_MIGRATION_FAILED`, zero tables, marker, main DB unchanged; missing backup; version mismatch; restore without confirm |
| TC-043 | `db::tests::tc043_*`, `daemon::tests::tc043_db_dispatch_*`, `client::tests`, `ipc.test.ts` | real status/result shapes | undeclared fields, missing args, `confirm=false`, same-key different-body conflict, daemon unreachable, short correlation ids |
| TC-105 | `ipc.test.ts` DB facade cases; `client.rs` daemon round trip | payload/result round trip | n/a (client gate is WP-F) |
| TC-106 | `db::tests::tc106_*`, `ipc.test.ts` | same-key replay for migrate/backup/restore | replay must not create a second snapshot / pre-restore snapshot; conflict |
| TC-109 | `db::tests::tc109_*`, `daemon::tests::tc109_*`, `tests/test_client_validation_contracts.py` | probe-derived states; schema conformance | corrupt DB → `ERROR`; marked DB → `UNSTARTABLE`; eighth command alias rejected by ACL |
| TASK-I1.1-005 backfill | same DB/CLI surface (GUI execution is WP-F) | migrate/backup/replay/cid and injected failure are executable from `Database (diagnostics)` + `Failure Injection (diagnostics only)` | injected failure leaves the scratch DB unstartable; main DB unchanged |

## Five registration points (kept atomic in the Rust commit)

| # | Point | Contract 1.5.0 content | Guard |
|---|---|---|---|
| 1 | `src-tauri/desktop/build.rs` `AppManifest.commands` | 7 commands | `acl_tests` app-manifest parse |
| 2 | `src-tauri/desktop/capabilities/system-ipc.json` | 7 aliases, no wildcard/deny | `acl_tests` exact capability list + eighth-alias negative |
| 3 | `src-tauri/desktop/permissions/system-ipc.toml` + `permissions/autogenerated/*.toml` | 7 aliases and 7 autogenerated pairs, one file per command | `acl_tests` identifier + `commands.allow` equality |
| 4 | `src-tauri/desktop/src/lib.rs` `invoke_handler` | `system_*` (3) + `db_*` (4) | `acl_tests` command set, plus one real Tauri build by the client verifier |
| 5 | `src/src/shared/api/ipc.ts` `ALLOWED_COMMANDS` | exactly 7 | `ipc.test.ts` exact-array assertion (not a subset check) |

The ACL test was changed from a three-command constant to a seven-command one
and kept its "exactly this list" assertion; it also gained a negative assertion
that an eighth alias is not granted. `ipc.test.ts` likewise keeps the exact
seven-element deep-equal.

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
pre-restore snapshot.

## Restore safety chain (summary)

UI: row selection only (no path/SQL input) → modal with read-only binding →
checkbox → `Confirm Restore` disabled until checked. Command layer (daemon):
`confirm === true` → non-empty `idempotency_key`/`expected_version` →
`BackupId::new` → `load()` (checksum verified by 005) → `expected_version ==
metadata.schema_version` → idempotency check → `BackupStore::restore` (005 takes
`pre_restore` first) → assert `pre_restore` snapshot exists → upsert completed
idempotency row → audit line with `backup_id`/`expected_version`/
`pre_restore_backup_id`/`correlation_id`. Version mismatch, missing backup and
missing confirmation produce a stable code and **no** new backup file.

## Test commands — observed exit codes

`HARNESS_OBSERVED` on this machine (Windows 11 10.0.26200 x64, Node 26.13.0 /
pnpm 11.28.5, rustc/cargo 1.100.1, Python 3.12.14). Local green is not CI green:
CI pins Node 22.23.4 / pnpm 12.5.1 / rustc 1.98.1.

| Command | Exit | Note |
|---|---|---|
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | 0 | 44 passed, 0 failed (real temp SQLite files) |
| `cargo clippy --manifest-path src-tauri/desktop/Cargo.toml --all-targets -- -D warnings` | 0 | |
| `cargo fmt --check --manifest-path src-tauri/desktop/Cargo.toml` | 0 | also reformatted one pre-existing 015 line in `runtime.rs` (baseline was not rustfmt-clean under 1.100.1) |
| `cargo test` (root workspace, `src-tauri`) | 0 | 55 passed across the workspace |
| `cargo clippy --all-targets -- -D warnings` (root workspace) | 0 | |
| `cargo fmt --check` (root workspace) | 0 | |
| `pnpm --dir src test` | 0 | top-level 44 passed + component 32 passed |
| `pnpm --dir src run typecheck` | 0 | |
| `pnpm --dir src run lint` | 0 | |
| `pnpm --dir src run build` | 0 | prerequisite for the desktop crate's `frontendDist` (pre-existing 015 constraint) |
| `python3 tests/test_document_contracts.py` | 0 | commands=143 events=60 schema_defs=240 |
| `python3 tests/test_client_validation_contracts.py` | 0 | |
| `python3 tests/test_doc_encoding.py` | 0 | |
| `python3 tests/test_task_readiness.py` | 0 | |
| `python3 tests/test_schema_invariants.py` | 0 | |
| `python3 tests/test_i2_contracts.py` | 0 | |
| `python3 scripts/lint_sql.py` | 0 | |
| `python3 scripts/check_licenses.py` | 0 | Rust: 7 local members, 21 pinned third-party |
| `cd docs && sha256sum -c SHA256SUMS.txt` | 0 | run in an extracted LF tree of the 270 `docs/` blobs (the worktree is CRLF): all 270 lines `OK` |
| `python3 scripts/ci_plan_sync.py` | 1 (local only) | **environment artefact, not a diff**: `src-tauri/Cargo.lock` is unchanged, but `core.autocrlf=true` gives the worktree CRLF while the recorded digest is over LF blob bytes; `sha256(CRLF→LF)` = recorded `099d7fe1…`. Expect exit 0 on CI/Linux; the LF worktree run is recorded below. |

## Known limitations / plan deviations

1. **`db.restore` replaces the idempotency table.** Idempotency rows recorded
   after the restored snapshot are lost with the database content (restore
   semantics). The restore's own row is re-inserted after the replacement so the
   same-key replay guarantee holds for the operation that just ran; an older
   operation's key can legitimately be re-executed after a restore. Documented,
   not silent.
2. **First-migration idempotency is `session_only`.** The plan forbids
   pre-creating `command_idempotency` before the first migration (005's fresh
   detection). The status result and the log say `session_only`; after the first
   success it becomes `persistent`.
3. **Tauri argument deserialization drops undeclared top-level fields.** The
   daemon dispatch rejects undeclared fields, and the facade only ever builds
   the contract payload, but a direct `invoke` with an extra field would have it
   dropped before the daemon sees it. There is no way to reject it at the Tauri
   command boundary without a raw-body command, which would be a new pattern.
4. **`cargo fmt` touched a pre-existing 015 line.** `src-tauri/desktop/src/runtime.rs:81`
   (one `let` chain) was not rustfmt-clean under the local 1.100.1; the plan's
   `cargo fmt --check` gate required the reformat. No behaviour change.
5. **macOS is `NOT_TESTED`.** No macOS host/runner; this task does not touch
   macOS build inputs (`tauri.conf.json` unchanged) and the change is
   path-neutral, but no macOS build/GUI result is claimed.
6. **Local toolchain differs from CI pins.** Local Node/pnpm/rustc are newer
   than the pinned CI versions; local exit codes here do not prove CI green.
7. **`ci_plan_sync.py` local exit 1** is the CRLF digest artefact described in
   the table; no file in the diff changes `src-tauri/Cargo.lock` or
   `cargo-lock.sha256`.
8. **Desktop crate tests need the front-end bundle (`src/dist/web`).**
   `tauri::generate_context!()` resolves `frontendDist` at compile time, so on a
   fresh checkout `pnpm --dir src run build` must run before
   `cargo test --manifest-path src-tauri/desktop/Cargo.toml`. This is the
   pre-existing 015 constraint (its QA matrix also runs `pnpm build`);
   `tauri.conf.json` is unchanged by this task. The harness here ran the build
   first and then the desktop tests.

## What this note does NOT claim

No gate result. The client verifier (WP-F) must build the client from the final
PR head SHA, install it, and run the five frozen scenarios
(`CLIENT-TASK-I1.1-016-01/02/03` and the 005 backfill
`CLIENT-TASK-I1.1-005-01/02`) before 005's G-CLIENT can be recorded PASS.
