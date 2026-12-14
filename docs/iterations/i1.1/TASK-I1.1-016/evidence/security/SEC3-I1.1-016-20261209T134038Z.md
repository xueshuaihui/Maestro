# G-SEC · SEC3-I1.1-016 · Desktop/DB Diagnostics security, performance & accessibility review (round 3, fix round)

| field | value |
|---|---|
| `sec_id` | `SEC3-I1.1-016-20261209T134038Z` |
| `reviewed_head_sha` | `36e7ea8709b672f01394f798d203f07ef3d4497c` |
| base | `1bb58d2648b8027211aa09ad58378acea6a411df` (`main`) |
| task | `TASK-I1.1-016` — Desktop/DB Diagnostics wiring & command contract (D3) |
| gate | `G-SEC` (security / performance / accessibility) |
| role | independent security-reviewer (did not write this code) |
| worktree | `C:/Users/xuesh/.maestro/worktrees/w-cr3` (detached `36e7ea8`; `git status` clean; read-only — no commits/branch/merge/tracked edits) |
| environment | Windows 10.0.26200 x86_64. **MSVC** toolchain `stable-x86_64-pc-windows-msvc` via rustc/cargo 1.100.1 (the default `*-windows-gnu` host has no `dlltool.exe` on PATH and cannot link `windows-sys`; the gnu attempt failed at toolchain level, not repo level). VS 2022 BuildTools 14.44.35207 + Windows SDK 10.0.26100.0. Node 22.23.4 / pnpm 12.26.0 / Python 3.13.14 (PyYAML + jsonschema). CI pins (Rust 1.98.1 / Node 22 / pnpm 12) are authoritative and were not run here. Build is a **debug** profile. |
| build artifacts | `CARGO_TARGET_DIR=D:/maestro-build/sec3-msvc` (C: had ~3 GB free; repo `target/` untouched); scratch copy `sec3/src-copy` for the a11y render test |
| verdict | **PASS_WITH_NON_BLOCKING_RESIDUAL** — **0 new findings**; SEC-01/SEC-02/SEC-04/SEC-05 accepted per D-3, SEC-03 partly fixed, SEC-06/SEC-07 accepted per D-4 |

> **Validity:** this report is bound to `36e7ea8`. Any later PR commit must be docs-only
> evidence; a **code** commit after `36e7ea8` voids this report and requires a full
> re-run of every G-SEC method on the new head SHA.

## 0. Scope and method

Scrutinised the un-reviewed **fix round** `e99a76e → 36e7ea8` (`e47477f` production code in
`client.rs`, `db.rs`, `lib.rs`, `App.tsx`, `DiagnosticsPage.tsx`, `ipc.ts`; `2482823`
test-only CRLF fix; `0c1921c`/`36e7ea8` docs), re-verified the destructive `db.*` surface
against the real daemon on scratch data directories, and re-measured every number at
`36e7ea8` (nothing carried over from round 1). No repository file was edited; all artefacts
are under `C:/Users/xuesh/.maestro/scratch/i1.1-016-verify/sec3/`.

**Fix-round delta, judged security-relevant and positive:** `audit_token` neutralises caller
control characters before an audit line (`db.rs:280`); restore error/success lines carry
`backup_id`/`expected_version`/`pre_restore_backup_id` (`db.rs` restore/`finish_error`);
`write_idempotency` threads the real operation `correlation_id` (kills the hard-coded
`"idempotency"` cid, `db.rs:1541-1549`); `list_backups` returns early when `backups/` is
absent, so `db.getStatus` no longer creates the directory (`db.rs:530-535`); the Tauri-layer
`confirm=false` rejection is now logged with the same cid (`lib.rs:347,495-496`). The ACL
test now parses the real `generate_handler![…]` (fifth registration point) and adds a genuine
eighth-handler negative (`lib.rs:798-985`). `contracts/ipc.schema.json` changed 926 lines but
is **semantically identical** to `e99a76e` except one description sentence (proved by JSON
`sort_keys` comparison); no new/varied `$def` or command.

Commands run (all at `36e7ea8`):

| command | exit | result (log) |
|---|---|---|
| `cargo build --manifest-path src-tauri/desktop/Cargo.toml --locked` (MSVC) | 0 | binary `maestro-desktop.exe` 16.7 MB (`cargo-build-desktop-msvc.log`) |
| `cargo test … --locked` (MSVC) | 0 | **55 passed, 0 failed** (`cargo-test-desktop-msvc.log`) |
| `pnpm --dir src run typecheck` | 0 | `typecheck-36e7ea8.log` |
| `pnpm --dir src run lint` (`--max-warnings 0`) | 0 | `lint-36e7ea8.log` |
| `pnpm --dir src run test` | 0 | 44 node + 32 component (`frontend-test-36e7ea8.log`) |
| `pnpm --dir src run test:components` | 0 | 32/32 (`frontend-components-36e7ea8.log`) |
| `pnpm --dir src run build` | 0 | vite build, chunk-size warning only (`frontend-build-36e7ea8.log`) |
| `python tests/test_document_contracts.py` | 0 | `commands=143 events=60 schema_defs=240 tasks=132 cards=132` (`py-guards-run.log`) |
| `python tests/test_schema_invariants.py` | 0 | `ALL INVARIANT TESTS PASSED` |
| `python tests/test_client_validation_contracts.py` | 0 | `tasks=132, acceptance_criteria=373, scenarios=373` |
| `python tests/test_doc_encoding.py` | 0 | `2512 files` UTF-8 strict |
| `python scripts/check_licenses.py` | 0 | PASS — Rust 7 local + 21 pinned; node whitelist PASS (`check_licenses-36e7ea8.log`) |
| `python scripts/lint_sql.py` | 0 | PASS (6 files) (`lint_sql-36e7ea8.log`) |
| real-daemon abuse harness (58 cases) | 0 | **58/58** (`abuse-run-36e7ea8.log`, `abuse-results.json`) |
| SEC-01 residual reproduction | reproduced | replay → `BACKED_UP`, backup_count 2→3 (`sec01-repro-36e7ea8.log`) |
| perf/serialisation probe | measured | status cost + `RESOURCE_BUSY` (`perf-status-36e7ea8.log`) |
| scratch a11y render tests (7) | 0 | 7/7 (`a11y-render-36e7ea8.log`) |

## 1. Destructive `db.restore` abuse (real daemon, real loopback JSON-RPC)

The daemon was started from the `36e7ea8` MSVC build with
`--daemon --runtime-dir <scratch>/runtime --db-dir <scratch>/data`, its token read from the
published `daemon.json`. The harness (`abuse_harness_sec3.ps1`) drives the real TCP transport.

| abuse class | cases | expected | observed |
|---|---|---|---|
| confirmation: `false` / missing / `"true"` string / `1` number | 4 | `IPC_INVALID_ARGUMENT`, no DB created | all 4 rejected; `maestro.db` absent afterwards |
| malformed/traversal `backup_id`: `..\..\escape`, `../../escape`, `..`, `.hidden`, `a/b`, `a\b`, `C:\Windows\notepad.exe`, `a`×129, `bad\|pipe`, NUL byte, embedded newline, empty | 12 | `IPC_INVALID_ARGUMENT`, no file write | all 12 rejected; `maestro.db` absent; the embedded newline is rendered `bad?line` in the audit line |
| valid-format unknown id `backup.db` | 1 | `DB_BACKUP_NOT_FOUND`, state unchanged | `DB_BACKUP_NOT_FOUND`; state still `NOT_INITIALIZED` (empty app-data file only — SEC-06) |
| `expected_version='9.9.9'` vs a 1.4.0 snapshot (live READY DB) | 1 | `DB_RESTORE_VERSION_MISMATCH`, **no** pre-restore snapshot | mismatch; `backup_count` 1→1; live DB stayed `READY`/`1.4.0` |
| `confirm=false` with a **real** backup id on a live DB | 1 | reject, no snapshot | `IPC_INVALID_ARGUMENT`; `backup_count` unchanged |
| confirmed restore | 1 | `RESTORED` + real pre-restore snapshot | `RESTORED`; `pre_restore` `.db` exists on disk |

Enforcement is **three-layered**: Tauri (`lib.rs:495`), daemon dispatch
(`daemon.rs:816-832`, checks `confirm === true` *before* calling the DB layer, after auth) and
`db.rs` (`restore(..., confirm)`). `BackupId` rejects traversal/control bytes before any DB
open, so a hostile id cannot steer a file write. Version binding is checked **before** 005
`store.restore` (`db.rs` ~1127-1140), so a mismatch leaves zero destructive side effect
(the only DB write is a fail-closed `STATE_FAILED` ledger row; no data replaced, no snapshot).

## 2. Idempotency replay (no second side effect)

| test | expected | observed |
|---|---|---|
| `db.migrate` same key+body | `IDEMPOTENT_REPLAY` | replay, no re-migration |
| `db.backup` same key+body | `IDEMPOTENT_REPLAY`, no second file | replay, `backup_count` 1→1 |
| `db.restore` same key+body | `IDEMPOTENT_REPLAY`, no third snapshot | replay, `backup_count` 2→2 |
| same restore key, different `expected_version` | `IDEMPOTENCY_CONFLICT`, retryable=false, no payload | conflict; message `same idempotency_key was used with a different request body` |
| restore key replayed with `confirm=false` | refused, not a replay bypass | `IPC_INVALID_ARGUMENT`, no snapshot |
| `db.migrate` with `db.backup`'s client key | new op, not a cross-method replay | `NOOP`, `replayed=false` |
| in-flight (young) `processing` row | retryable conflict | unit test `tc043_an_in_flight_processing_row_is_a_retryable_conflict` ok |

Key construction remains `{method}|{target_scope}|{client_key}` with `BackupId` forbidding `|`
and hex migrate/backup scopes → injective, no cross-method/target collision.

**SEC-01 — accepted residual, unchanged, reproduced (not a new finding).** After the confirmed
restore, the live `command_idempotency` row `db.backup|14248a6a…|k-backup-1` is back to
`processing` (rewound from the snapshot; `db-inspect-36e7ea8.log`). Aging that row past the TTL
and restarting the daemon (startup recovery → `unknown`, `decide` → Proceed) let the **same**
key execute again: `db.backup` returned **`BACKED_UP`** and `backup_count` **2 → 3**
(`sec01-repro-36e7ea8.log`). This is exactly D-3's accepted ledger-rewind residual; the fix
round did not alter the `idempotency_begin`-before-`store.create` ordering (documented at
`db.rs:15-20`). Confirmation is still **not** bypassable by replay (verified above).

## 3. Five registration points (exactly seven, no wildcard/deny/eighth)

| point | content | verdict |
|---|---|---|
| `build.rs` `AppManifest::commands` | 3 `system.*` + 4 `db.*` (`build.rs:194-202`) | ✓ exactly 7 |
| `capabilities/system-ipc.json` | 7 `allow-*` aliases, no `*`, no `deny-*`, `windows:["main"]` | ✓ |
| `permissions/system-ipc.toml` (+ 4 `permissions/autogenerated/db.*.toml`) | 7 aliases, each `commands.allow` = exactly one command | ✓ |
| `lib.rs` `invoke_handler` | `generate_handler![system_get_status, system_get_version, system_shutdown, db_get_status, db_migrate, db_backup, db_restore]` (`lib.rs:532-540`), each `#[command(rename=…)]` | ✓ |
| `ipc.ts` `ALLOWED_COMMANDS` | exactly 7 (`ipc.ts:10-18`) | ✓ |

`acl_tests::capabilities_allow_only_the_seven_registered_commands` asserts **set equality**,
rejects wildcard/deny, parses the real `generate_handler!` and requires each handler to carry
its `#[command]`, and adds a genuine eighth-handler negative — **ok** in the 55-test run. The
dot-form autogenerated `allow-db.*` identifiers exist but are not referenced by the capability
(015-proven alias pattern).

## 4. Secrets / data hygiene

- **No token/secret in DB.** `inspect_abuse_db.py` scanned every text column of all 60 tables
  for `token|secret|api_key|password` and for the literal harness token: **0 hits**
  (`db-inspect-36e7ea8.log`). The populated `command_idempotency` rows hold only command name,
  SHA-256 request hash and the public result JSON.
- **No token/secret in daemon logs.** The literal token appears **0** times in
  `abuse-daemon-stdout.log`/`stderr`; `secret|api_key|password|private_key` → 0.
- **No token in backups/`.meta`.** `.meta` stores `source_digest` (SHA-256 of the path), not the
  absolute path; snapshots are SQLite copies of the control-plane DB.
- **Audit integrity (fix-round improvement).** Caller input on audit lines is control-char
  neutralised (`audit_token`, `db.rs:280`): the newline-in-`backup_id` case logged
  `backup_id=bad?line`, so a caller cannot forge a second audit entry.
- **SEC-07 — accepted diagnostics behaviour, unchanged.** 005 human messages are forwarded
  verbatim; `DB_OPEN_FAILED` can name the app-data path and include driver text, and frozen
  scenario 02 *requires* the injected syntax-error text to be visible. These paths are contract
  fields shown in dedicated rows; **no token/secret/PII** was found. The restore error audited
  message (`snapshot {id} … expects {version}`) carries only the public `backup_id`.

## 5. Dependency / licence

- `scripts/check_licenses.py` reads **only** `src-tauri/Cargo.lock` (root workspace) and
  `src/node_modules`; it **PASSes** at `36e7ea8` (7 local members, 21 pinned third-party; node
  whitelist PASS).
- **Root workspace lock:** base→head **0 added, 0 removed** (`src-tauri/Cargo.lock` unchanged
  by the PR). **Desktop workspace lock** (`src-tauri/desktop/Cargo.lock`, own workspace):
  base→head **+12 = 11 crates.io + 1 local path** — `block-buffer 0.10.4`, `cpufeatures 0.2.17`,
  `crypto-common 0.1.7`, `digest 0.10.7`, `fallible-iterator 0.3.0`,
  `fallible-streaming-iterator 0.1.9`, `generic-array 0.14.7`, `libsqlite3-sys 0.40.0`,
  `rusqlite 0.43.0`, `sha2 0.10.9`, `vcpkg 0.2.15` (all exact root pins, MIT/Apache-2.0) +
  `maestro-infrastructure 0.1.0` (local path, `publish=false`). **Fix round: 0 added / 0
  removed** (`lock-delta-36e7ea8.log`). No `git+`, no `[patch]`, no duplicate version.
- **SEC-04 — known gap (accepted, D-3):** the desktop `Cargo.lock` is shipped in the binary but
  is **not** read by the licence guard; today it adds only already-reviewed pins, but a future
  desktop-only dependency would evade the guard automatically.

## 6. Resource / DoS

- **`db.getStatus` cost is O(total backup bytes)** (`list_backups` re-`load()`s + SHA-256s every
  snapshot). Real-daemon measurement, 3 timing reps, **debug** build (`perf-status-36e7ea8.log`):

  | backups | total MB | median ms | ms/MB |
  |---|---|---|---|
  | 3 | 2.719 | 101.8 | 37.4 |
  | 12 | 10.938 | 276.7 | 25.3 |
  | 30 | 27.578 | 1253.0 | 45.4 |

  Linear in total bytes; 30 backups ≈ 1.25 s (debug) against the 30 s mutation budget. With no
  retention (explicit non-goal) a large backup set can exceed the budget → **SEC-05 accepted
  (D-3)**. Fix-round improvement: `db.getStatus` no longer creates `backups/` (verified: fresh
  dir stays absent after a status call; unit test `tc109_get_status_does_not_create_the_backup_directory` ok).
- **Mutation serialisation holds.** Two concurrent `db.restore` frames on two connections →
  `A=RESTORED`, `B=RESOURCE_BUSY` (mutation gate `try_lock`, `db.rs:1016`); a second concurrent
  mutation cannot interleave a replace. `MUTATION_TIMEOUT_MS = 30_000` (`client.rs:33`).
- **No wedge:** reserved/error paths return promptly; the daemon answered on a second
  connection after every rejection in the harness.

## 7. Filesystem boundaries

- Complete file census (`abuse-files.txt`): only `<data>/maestro.db`, `<data>/backups/*.db|*.meta`,
  `<data>/migrations/0001..0004.sql`; the "no files outside the app-data root" assertion passed
  (0 outside). All backup files sit under `data/backups` only.
- The client cannot steer any path: no `db.*` request has a path field (schema + daemon
  whitelists reject undeclared extras); `BackupId::new` + `snapshot_path`/`metadata_path` keep
  every snapshot inside `backups/`.

## 8. Accessibility of the new Diagnostics DB controls

Source review of `DiagnosticsPage.tsx` + **7/7** scratch render tests (`a11y-render-36e7ea8.log`,
rendered with a real `DbStatusView` and a real `DbMutationView` via `react-dom/server`):

| requirement | evidence | judgement |
|---|---|---|
| named DB / injection regions | `aria-label="Database (diagnostics)"`, `aria-label="Failure Injection (diagnostics only)"` | PASS |
| distinct, explicit control names | Refresh DB Status / Create / Migrate / Backup Now / Restore… / Inject Failing Migration / Run Injected Migrate / Refresh Injection Status | PASS |
| dynamic result/error announced | `role="status"` + `aria-live="polite"` with text + icon `aria-hidden` | PASS |
| **fix-round:** mutation result readable & named | `<dl aria-label="Last DB response fields">` with Result Kind/State/Backup ID/Snapshot Path/Metadata Path/Schema Version/Pre-restore Backup ID/Correlation ID; snapshot-path value rendered | PASS |
| **fix-round:** status snapshot separated | second `<pre aria-label="Last DB status snapshot">`; auto-refresh cannot overwrite the mutation panel | PASS |
| primary IPC response + selection | `<pre aria-label="Last DB IPC response">`; per-row `aria-label="Select backup <id> for restore"` | PASS |
| **fix-round:** no double-submit via keyboard | when `dbBusy=true` the ≥4 mutating buttons carry `disabled` (render delta ≥ 4) | PASS |
| injection block not confusable | fixed read-only Target Database + "the main database file is never the injection target" | PASS |

Limitations recorded (not blocking, same as round 1): on-device Tab order / UIA announcement of
the restore modal were **not exercised here** (no installed client built from this SHA in this
session) — **G-CLIENT** owns that, exactly as 015 recorded `a11y_tab_order_not_exercised_on_device`.

## 9. Build / supply-chain

- New dependency is a **local path inside the repo**; `desktop/Cargo.toml` has no `[patch]`, no
  `git=`, and both locks have no non-crates.io source. The path crate is a root workspace member,
  `publish=false`.
- Four migrations embedded with `include_str!` (repo-internal bytes); `tauri.conf.json` bundle
  resources untouched.
- SEC-02 (accepted, D-3): `ensure_migrations_dir` writes a migration only when absent, so a
  **same-user** process could pre-seed `<app data>/migrations/` before first use; this is outside
  the IPC boundary (no path/SQL parameter exists) and equals the accepted per-user app-data trust.
  Post-first-use edits are caught by the ledger checksum.

## 10. Findings

**No new findings at `36e7ea8`.** Critical/High/Medium/Low new = 0. The fix round is
security-positive and shrinks the accepted residuals. Disposition of the round-1 items on the
new SHA:

| id | sev | status at `36e7ea8` |
|---|---|---|
| SEC-01 — restore rewinds the in-DB idempotency ledger | Low | **unchanged, reproduced** (`BACKED_UP`, 2→3); accepted (D-3), registered follow-up. Not a new finding. |
| SEC-02 — same-user pre-seed of `migrations/` | Low | **unchanged**; outside IPC threat model; accepted (D-3). |
| SEC-03 — cid/audit gaps on failure paths | Low | **partly fixed:** (a) real op cid now threaded (`db.rs:1541-1549`, test `tc043_a_failed_idempotency_write_uses_the_operation_correlation_id`); (b) restore error lines now carry `backup_id`/`expected_version`/`pre_restore_backup_id` (`tc043_restore_error_audit_line_carries_every_bound_field`); (c) Tauri-layer `confirm` rejection now logged with the same cid (`lib.rs:347,495-496`). Residual info: the **daemon pre-dispatch** `confirm` rejection line carries no bindings because it rejects before reading the fields — by design, not a finding. |
| SEC-04 — desktop lock outside licence guard | Info | **unchanged**; accepted (D-3) with follow-up. |
| SEC-05 — `getStatus` O(total bytes), no retention | Low | **unchanged cost, one improvement** (`getStatus` no longer creates `backups/`); accepted (D-3) with follow-up. |
| SEC-06 — valid-format unknown id creates an empty DB | Info | **unchanged**; new test pins `getStatus` read-only; accepted (D-4). |
| SEC-07 — error text can expose app-data paths / driver text | Info | **unchanged**; no secret/PII; accepted (D-4). |

## 11. Observations (not findings)

- Environment deviation: the default `*-windows-gnu` Rust host cannot link `windows-sys` here
  (`dlltool.exe` absent from PATH; msys2 dlltool produced an incompatible import archive). The
  review used the **MSVC** toolchain (the canonical Windows/MSI target); this is a host/toolchain
  artefact, not a repository failure. Absolute perf numbers are from a **debug** build and are
  pessimistic versus a release build.
- The 30 s budget constant is correct but still unpinned by a test (only 800 ms / 3 s are pinned
  in `client.rs`); G-AUTO may add a pin.
- `db.getStatus` `backup_count` vs `backups.length` consistency is fail-closed in the TS facade
  (`ipc.ts`); good.
- `contracts/ipc.schema.json` 926-line diff is reindent-only plus one documentation sentence
  (adds the pre-existing `IPC_ERROR`/`RESOURCE_BUSY` to the Error description); proved
  semantically equal (no schema surface change).

## 12. Verdict

All nine G-SEC evidence areas are **PASS** with real execution at `36e7ea8`: the destructive
`db.restore` protections (server-side confirmation at three layers, validated `backup_id`,
version binding before replacement, automatic verified pre-restore snapshot, serialised
mutations) hold under 58/58 real-daemon abuse attempts; idempotent replay of migrate/backup/restore
produces no second side effect and confirmation is not bypassable; the allowlist is exactly seven
commands across all five registration points (no wildcard/deny/eighth); no token/secret/PII appears
in the DB, backups, `.meta`, or sanitised logs, and audit lines are now injection-safe; the root
workspace gained zero packages and the desktop delta is eleven already-pinned permissive crates
plus one in-repo path dependency (SEC-04 guard gap stated); `db.getStatus` cost is linear in total
backup bytes (SEC-05) and the mutation gate returns `RESOURCE_BUSY` under concurrency; and the new
Diagnostics DB controls are accessible by source and 7/7 rendered-markup evidence.

The gate is **PASS_WITH_NON_BLOCKING_RESIDUAL**: **0 new findings**; SEC-01/SEC-02/SEC-04/SEC-05
remain the accepted low/info residuals per D-3 (SEC-03 now partly remediated), and
SEC-06/SEC-07 remain accepted per D-4. On-device keyboard/UIA verification of the restore modal
remains **G-CLIENT**'s evidence item, not a G-SEC finding.
