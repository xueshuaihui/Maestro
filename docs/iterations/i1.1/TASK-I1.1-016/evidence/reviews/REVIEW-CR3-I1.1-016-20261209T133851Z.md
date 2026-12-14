# REVIEW — G-CR / TASK-I1.1-016 (round 3, re-review of the fix head)

| Field | Value |
|---|---|
| `review_id` | `CR3-I1.1-016-20261209T133851Z` |
| `reviewed_head_sha` | `36e7ea8709b672f01394f798d203f07ef3d4497c` |
| `base_sha` | `1bb58d2648b8027211aa09ad58378acea6a411df` (`origin/main`) |
| `branch` | `feature/TASK-I1.1-016/claim-i1.1-016-27e486fb-b587-4b51-a073-8723d4b3c434` |
| `role` | `code_reviewer` (independent; not an author of any reviewed commit) |
| `gate` | `G-CR` |
| `reviewed_at_utc` | `2026-12-09T13:38:51Z` |
| `decision` | **APPROVE** (code level) — 0 blocker / 0 major / **1 new minor (write-scope)**; all round-1 findings closed/registered |

**Method / read-only.** Reviewed the exact SHA `36e7ea8` in `C:/Users/xuesh/.maestro/worktrees/w-cr3` (LF checkout) and the byte-identical CRLF checkout `C:/Users/xuesh/.maestro/worktrees/w-cr3-crlf` (988 CRLF / 0 bare LF on `src/lib.rs`). No tracked file was committed, and every scratch mutation was reverted with `git checkout --`; `git status --porcelain` is empty in both worktrees at the end and every restored file's `git hash-object` equals its indexed blob. All cargo invocations used `CARGO_TARGET_DIR` on `D:` (`D:/maestro-build/cr3`, `D:/maestro-build/cr3-root`, `D:/_maestro-verify/cr3/cargo-target-crlf`); `C:` (~3 GB free) never received a build. Implementer claims were treated as claims until independently reproduced.

## 0. Command / exit table (all on `36e7ea8` unless noted)

| Command | Exit | Result |
|---|---|---|
| `git rev-parse HEAD` / `status --porcelain` (w-cr3) | 0 | `36e7ea8…`; clean |
| `git diff --shortstat 1bb58d2...36e7ea8` | 0 | 290 files, +80349 / −92 (≈235 are archived capture payloads under `evidence/verifier/…`) |
| `git diff --name-only -- docs/tasks/tasks.yaml` | 0 | **empty** (no status/claim/completion edit) |
| `git diff --name-only -- src-tauri/crates` | 0 | **empty** (no upstream crate edit) |
| `python tests/test_document_contracts.py` | 0 | `commands=143 events=60 schema_defs=240` → PASS |
| `python tests/test_schema_invariants.py` | 0 | `foreign_key_check []` / ALL PASS |
| `python tests/test_i2_contracts.py` | 0 | PASS |
| `python tests/test_client_validation_contracts.py` | 0 | PASS (373 scenarios) |
| `python tests/test_doc_encoding.py` | 0 | 2512 files strict; 250 binary payloads skipped |
| `python scripts/lint_sql.py` / `check_licenses.py` | 0 / 0 | PASS (Rust 7 local, 21 third-party) |
| `pnpm --dir src run typecheck` / `lint` | 0 / 0 | clean |
| `pnpm --dir src run test` | 0 | **44 node + 32 component = 76 pass / 0 fail** (includes `test:components`) |
| `pnpm --dir src run build` | 0 | `✓ built in 20.64s` (frontendDist prereq) |
| root `cargo fmt --check` | 0 | clean |
| root `cargo clippy --workspace --all-targets -- -D warnings` | 0 | clean (14.8s)¹ |
| root `cargo test --workspace` | 0 | **81 pass / 0 fail** (14+4+3+5+50+3+2) |
| desktop `cargo fmt --check` | 0 | clean |
| desktop `cargo clippy --all-targets -- -D warnings` | 0 | clean¹ |
| desktop `cargo test` (LF w-cr3) | 0 | **55 pass / 0 fail** |
| desktop `cargo test` (**CRLF w-cr3-crlf, 988 CRLF**) | 0 | **55 pass / 0 fail** — QA2-01 proof |
| LF throwaway `python scripts/ci_plan_sync.py` | 0 | PASS (17 steps, cargo.lock digest current) |
| LF throwaway `cd docs && sha256sum -c SHA256SUMS.txt` | 0 | **505 OK / 0 FAILED** |
| Mutation A — `client.rs` absent `ERROR`→`NOT_CONFIGURED` | **101** | RED at `client.rs:644` `left:"NOT_CONFIGURED" right:"ERROR"`; restored |
| Mutation B — `db.rs` audit label `pre_restore_backup_id=`→`pre_restore=` | **101** | RED at `db.rs:2643`; restored (panic shows the *real* error line carries all bound fields) |
| Mutation C — real 8th `generate_handler!` + `#[command(rename="db.extra")]` | **101** | RED at `lib.rs:966` registers `[…,"db.extra"]`; after `git checkout --` → 1 passed, blob `4f0100b6…` == HEAD |
| root `cargo test` / front `pnpm test` / desktop `cargo test` (re-runs) | 0 | unchanged |

¹ First root clippy attempt exited 101 because `gcc.exe` was not on `PATH` (cc-rs), and the first desktop clippy attempt exited 101 on a transient `generate_context!` build-script race; both were resolved by adding `C:/msys64/mingw64/bin` to `PATH` / a warm re-run. These are **environment** issues, not code failures — the re-runs are green and match the QA2 round (which used the same mingw PATH).

## 1. Diff vs card write scopes

Card scopes: `contracts/{commands,ipc.schema,events}`, `src-tauri/desktop/`, `src/src/features/diagnostics/`, `src/src/shared/api/ipc.ts`, `src/src/app/`, `src/src/ipc.test.ts`, `tests/`, `docs/`.

Non-evidence changed paths (all verified) map cleanly to scope **except one**:

| Path | In card scope? |
|---|---|
| `contracts/commands.yaml`, `events.yaml`, `ipc.schema.json` | ✅ |
| `src-tauri/desktop/{Cargo.toml,Cargo.lock,build.rs,capabilities/*,permissions/*,src/{client,daemon,db,lib,runtime}.rs}` | ✅ |
| `src/src/app/App.tsx` | ✅ |
| `src/src/features/diagnostics/DiagnosticsPage.tsx` | ✅ |
| `src/src/shared/api/ipc.ts` | ✅ |
| `src/src/ipc.test.ts` | ✅ |
| `tests/test_doc_encoding.py`, `tests/test_document_contracts.py` | ✅ |
| `docs/**` (incl. `docs/10`,`docs/24`,`FILE_INDEX.txt`,`SHA256SUMS.txt`, `evidence/**`) | ✅ |
| **`src/src/state-machine.test.ts`** | ❌ **not in any scope** — see CR3-01 |

**Out-of-scope: 1 file** (test-only). `docs/tasks/tasks.yaml`: 0 lines. `src-tauri/crates/**`: 0 lines. `src-tauri/desktop/tauri.conf.json`, `src/package.json`, `src/pnpm-lock.yaml`, root `migrations/**`: 0 lines. Root `src-tauri/Cargo.lock`: byte-identical to base.

## 2. Contract additive-only — PASS

Base→head (`git show` both refs, Draft-2020-12 JSON/YAML parse):
- `$defs`: **232 → 240**, exactly `DbGetStatusRequest/Result`, `DbMigrateRequest/Result`, `DbBackupRequest/Result`, `DbRestoreRequest/Result` added; **0 removed**; the only pre-existing def touched is `$defs/Error`, which merely **gains `description`** (key list `[type,required,properties,additionalProperties]` → `[description,type,required,properties,additionalProperties]`) — no field/type/validation change.
- `commands.yaml`: **139 → 143**; four appended `db.getStatus` (mutating `false`), `db.migrate`/`db.backup`/`db.restore` (mutating `true`, `idempotency_required: true`); **0 removed**; prior 139 in unchanged order (`head[:139]==base`).
- `events.yaml`: **60 → 60**, zero additions/changes.
- `DbRestoreRequest.required == [idempotency_key, backup_id, expected_version, confirm]`, `confirm == {"const": true}`.
- All 8 new defs are `additionalProperties:false`.

Verdict: additive-only genuinely achieved, not merely asserted.

## 3. Five registration points — PASS (all seven commands, atomic)

| # | Point | Evidence | Count |
|---|---|---|---|
| 1 | `build.rs` `AppManifest.commands` | `build.rs:195-201` | 7 (`system.getStatus/getVersion/shutdown` + `db.*4`) |
| 2 | `capabilities/system-ipc.json` `permissions` | file body | 7 aliases, no wildcard/deny |
| 3 | `permissions/system-ipc.toml` + `permissions/autogenerated/db.*.toml` | file bodies | 7 aliases + 4 pairs, 1 file/command |
| 4 | `lib.rs` `generate_handler![…]` | `lib.rs:532-540` | 7 (`system_get_status/version, system_shutdown, db_get_status/migrate/backup/restore`) |
| 5 | `ipc.ts` `ALLOWED_COMMANDS` | `ipc.ts:10-18` | exactly 7 |

`acl_tests` now genuinely guards point 4 (`lib.rs:852` `registered_command_names` parses the real `generate_handler!` + `#[command(rename)]`, asserts exactly the seven) and its eighth-handler negative is substantive — proven by Mutation C (RED at `lib.rs:966`). The capability eighth-alias negative is now a real `widened_permissions` + `assert_ne!` check (`lib.rs:904-909`), not the old hardcoded tautology.

## 4. Version carriers 1.5.0 — PASS

`commands.yaml:1` `contract_version: 1.5.0`; `events.yaml:1` `1.5.0`; `ipc.schema.json:4` title `Maestro IPC Contract 1.5.0`; `lib.rs:568` `assert_eq!(identity.contract_version, "1.5.0")` (env from `build.rs` title). All four agree.

## 5. Real DB / no stub & real DB state — PASS

`db.rs:54-56` imports the real 005 API (`Db, DbConfig, MigrationRunner, BackupStore, BackupId, …`); `migrate`/`backup`/`restore` call the real runner/store (`db.rs` call sites); no `todo!`/`unimplemented!`/in-memory fake; the only "stub" text is the doc comment (`db.rs:5`) asserting there is none. `system.getStatus` uses `node.db.probe_state()` (`daemon.rs:576`), which reads the real files (`db.rs:404`, `:1594`). **B-1 is gone:** `client.rs:515,540,560` all report `"ERROR"`; `grep NOT_CONFIGURED` in `src-tauri/desktop/src` yields only comments (`client.rs:643`, `db.rs:24,2542`); the sole front-end occurrence is `ipc.test.ts:333`, which asserts the parser **rejects** it.

## 6. Idempotency scope — PASS

Key namespace `{method}|{target_scope}|{client_key}` (`db.rs:35,1863`); `target_scope` = first 16 hex of SHA-256 over the normalized DB path (migrate/backup) or the `backup_id` (restore); `request_hash` = SHA-256 of canonical JSON minus key (`db.rs:622,864,1040`); same key+different hash → `IDEMPOTENCY_CONFLICT` (`db.rs:1412`); fresh `processing` → retryable conflict; `recover_stale_processing` ages `processing`→`unknown` (`db.rs:416`); first migration is `session_only` then `persistent` (`db.rs:455,790,817`; audit now records `idempotency_scope_start=` at `db.rs:811`). All required recovery paths are tested (see §10).

## 7. Restore binding / confirmation — PASS (success + error audit)

Order (server → daemon): server-side `confirm===true` (`lib.rs:495`, `db.rs` dispatch), non-empty key/expected_version, `BackupId::new` traversal check, `BackupStore::load` (checksum via 005), `expected_version == metadata.schema_version` before replacement, idempotency check, 005 `restore` (takes pre-restore snapshot), assert `pre_restore` exists, re-upsert completed row, audit. **M-1 closed:** `restore_audit_fields` (`db.rs:299`) is wired into every success/error line (`db.rs:323` error format, `:337` success, used at `:1058,:1081,:1097,:1177,:1220`), so every line carries `backup_id`, `expected_version`, `pre_restore_backup_id` (`-` until it exists), and `correlation_id`. Mutation B (renaming that label) turned the guarding test red **and the panic output itself printed the real version-mismatch line with all four fields**.

## 8. Correlation-id audit — PASS

Every `db.*` audit builder interpolates `correlation_id` (e.g. `db.rs:323,337,508,642,660,801,811,869,887,940`); a ledger-write failure carries the real operation cid, not `"idempotency"` (test `db.rs:2671`).

## 9. Round-1 adjudication (independent)

| ID | Verdict | Proving location / evidence |
|---|---|---|
| **B-1** `NOT_CONFIGURED` in `system.getStatus` | **CLOSED** | `client.rs:515,540,560` = `ERROR`; guards `client.rs:644,665,677,691,738,747`; Mutation A RED→restore green. Residual only comments + `ipc.test.ts:333`. |
| **M-1** restore error audit fields | **CLOSED** | `db.rs:299-338`; success `:337`, error `:323`; Mutation B RED (panic prints full line) |
| **M-2** auto-refresh clobbers raw result; paths hidden | **CLOSED** | `App.tsx:178,182,183` (separate `dbStatusJson`/`dbResult`/`dbLast`); `refreshDbStatus` writes only `dbStatusJson` (`:258`); `DiagnosticsPage.tsx:218,219` renders *Result Snapshot Path* / *Result Metadata Path* |
| **M-3** ACL guard missed `invoke_handler`; tautological negative | **CLOSED** | `lib.rs:852` parser + `:961-986` real eighth negative; Mutation C RED at `:966` |
| **M-4** missing idempotency/recovery tests | **CLOSED** | `tc043_call_if_running_reports_daemon_unavailable_without_spawning`, `tc043_an_in_flight_processing_row_is_a_retryable_conflict`, `tc043_stale_processing_rows_become_retryable_after_startup_recovery`, `tc109_first_migration_session_only_failure_replays_from_the_session`, `tc109_the_first_migration_key_replays_after_the_persistent_switch`, `tc043_a_failed_idempotency_write_uses_the_operation_correlation_id` (`db.rs:2671`), `tc109_get_status_does_not_create_the_backup_directory` — all present, 55/55 pass |
| **M-5** false claims in `IMPLEMENTATION.md` | **CLOSED** | Note rewritten: dependency delta stated precisely (§WP-B), argument typing stated precisely (§WP-B `lib.rs` bullet), attempt-3 section states 988 CRLF (matches CRLF checkout). No false "deleted everywhere"/"wrong-typed→stable code"/"acl guards invoke_handler" claims remain. |
| **M-6** upstream 005 mid-copy window | **REGISTERED (not fixed, correctly)** | `evidence/DEFECTS.md` `DEF-I1.1-005-001`; `IMPLEMENTATION.md:291-296` explicitly says 016 does **not** claim the window closed; `GATE-DECISIONS.md` D-3. Stays upstream (open PR #75). Not falsely claimed fixed. |
| m-1 "only three codes" | **CLOSED** | `docs/10:64` now names `IPC_ERROR`/`RESOURCE_BUSY`; `$defs/Error` description extended |
| m-2 `getStatus` side effects | **PARTIALLY_CLOSED (accepted/documented)** | `list_backups` no longer creates `backups/` (test `tc109_get_status_does_not_create_the_backup_directory`); `-wal`/`-shm` documented (`IMPLEMENTATION.md:345-347`) |
| m-3 in-flight `processing` in snapshot | **CLOSED-as-accepted residual** | `GATE-DECISIONS.md` D-3 (same root as SEC-01; design change out of 016 scope) |
| m-4 lock/dependency wording | **CLOSED** | `IMPLEMENTATION.md` WP-B delta is precise (12 additions, 0 version changes; verified §below) |
| m-5 stale "Injection Armed" | **CLOSED** | `App.tsx:332` (success) and `:341` (failure) clear the arm |
| m-6 `Confirm Restore` not busy-gated | **CLOSED** | `DiagnosticsPage.tsx:295` `disabled={!restoreConfirmed || dbBusy}` |
| n-1 `$defs` indentation | **CLOSED (cosmetic)** | 240 defs parse as valid JSON; low-risk cosmetic |
| n-2 one `Create / Migrate` button | **CLOSED-as-accepted** | matches `docs/24` and frozen scenario step (`GATE-DECISIONS` D-3) |
| n-3 backup bytes parser ≥1 | **CLOSED** | non-negative parser; front-end tests pass |
| n-4 first-migrate log scope | **CLOSED** | `db.rs:811` adds `idempotency_scope_start=` |
| n-5 Applied/Waived show counts | **CLOSED-as-accepted** | scenario does not require the lists |

**Desktop `Cargo.lock` delta (verified):** 406→418 package-versions, **12 additions** (`maestro-infrastructure` path + `block-buffer, cpufeatures, crypto-common, digest, fallible-iterator, fallible-streaming-iterator, generic-array, libsqlite3-sys, rusqlite, sha2, vcpkg`), **0 removals, 0 version changes**; every added version already pinned in the root lock.

## 10. QA2 adjudication

| ID | Verdict | Evidence |
|---|---|---|
| **QA2-01** (blocker: CRLF-sensitive ACL fixture) | **CLOSED** | On the real CRLF checkout (`w-cr3-crlf`, `src/lib.rs` **988 CRLF / 0 bare LF**) `cargo test` → **55 passed / 0 failed, exit 0**. Fix `lib.rs:962 let lib_rs = lib_rs.replace("\r\n","\n");` normalises before mutation; guard still load-bearing (Mutation C red). Same blob also 55/0 on the LF checkout. |
| QA2-02 (manifest 505 scope) | **OPEN (governance, WP-F)** | `FILE_INDEX.txt` `File count: 505`, `SHA256SUMS.txt` 505 lines, 26 `.png` excluded; MANIFEST internally consistent (505 OK). This is a curated-scope decision for WP-F, not a code defect; do not block G-CR on it. |
| QA2-03 ("55 passed" not reproducible on CRLF) | **CLOSED** | 55/0 reproduced on CRLF after `2482823`; attempt-3 note documents the 988 CRLF precondition. |
| QA2-04 (doc-encoding suffix relaxation; FILE_INDEX header) | **OPEN (INFO)** | `.db/.db-wal/.db-shm` in `EXCLUDED_SUFFIXES`; header scope text stale — accepted/tracked by QA, code-neutral. |
| QA2-05 (`evidence/FIX-LOG.md` and role reports absent) | **OPEN (WP-F artifact)** | At `36e7ea8`: `FIX-LOG.md`, `reviews/`, `qa/`, `security/`, `result.json` all absent. Completion-definition artifact gap for WP-F; not a code defect. |

**`2482823` scope:** touches **only** `src-tauri/desktop/src/lib.rs` (+5 lines, the test module) — no `SHA256SUMS.txt` entry. The single `SHA256SUMS.txt` line that tracks `IMPLEMENTATION.md` was updated by `36e7ea8` (attempt-3 note). That entry `8002ef63c66177c3d517f291d84b76bed9607a581cee27e7b34874b5ff3f2a38` **equals** the git blob SHA-256 of `docs/iterations/i1.1/TASK-I1.1-016/evidence/IMPLEMENTATION.md` at `36e7ea8` (verified by `git show HEAD:… | sha256sum` and by `sha256sum` of the working file). `36e7ea8` did **not** touch `FILE_INDEX.txt`; `IMPLEMENTATION.md` is already indexed (line 114), so no index change is needed.

## 11. New findings

### MINOR

**CR3-01 — one changed line is outside every card write scope.** `src/src/state-machine.test.ts` (`db_state: "NOT_CONFIGURED"` → `"ERROR"`, one line in the `health()` test helper) was introduced by `e47477f` but `src/src/state-machine.test.ts` is listed in **none** of the card's write scopes (`…/app/`, `…/features/diagnostics/`, `src/src/ipc.test.ts`, `src/src/shared/api/ipc.ts`). It is **test-only**, touches no production code/contract, and is a direct consequence of the approved B-1 remediation (removing the banned sentinel from a fixture). Non-blocking; resolve by amending the card write scope to include `src/src/*.test.ts` **or** reverting the line (both acceptable). Reported honestly per `diff_vs_card_write_scopes`.

No other code-level findings. (Evidence/governance residuals — QA2-02/04/05 and the upstream M-6 — are WP-F/QA-owned and listed as residual risk, not code findings.)

## 12. AC verdicts (code level)

| AC | Verdict (code) | Basis |
|---|---|---|
| **AC-01** (real client: empty→migrate→backup→restore, real IPC reply + cid) | **PASS (code)** / G-CLIENT pending | real `db.*` handlers/IPC/SQLite; `snapshot_path`/`metadata_path` now rendered (`DiagnosticsPage.tsx:218,219`); 55+76 automated tests |
| **AC-02** (injected failing migration, no half-usable DB) | **PASS (code)** | real broken migration → `DB_MIGRATION_FAILED`, 0 tables, marker, main DB unchanged (`db::tests::tc035_injected_*`) |
| **AC-03** (explicit confirm + backup_id/expected_version/idempotency_key binding + pre-restore backup + cid audit) | **PASS (code)** | server-side confirm, BackupId+load, version binding before replacement, 005 pre-restore, full audit on success **and** error (M-1) |
| TASK-I1.1-005 backfill | **NOT_VERIFIED (WP-F)** | G-CLIENT-owned |
| macOS | **NOT_TESTED** | no host; unchanged limitation |

## 13. Decision

**APPROVE (code level).** All round-1 blockers/majors (B-1, M-1…M-6) are closed or correctly registered, QA2-01 is closed on a genuine CRLF checkout, the contract is strictly additive 1.5.0, the five registration points are consistent with a now-genuine `invoke_handler` guard, and every required command is green: root 81/81, desktop 55/55 (LF **and** CRLF), front-end 76/76, Python/contract/lint/license guards PASS, LF `ci_plan_sync` PASS and `sha256sum -c` 505/505 OK. Mutation probes confirm B-1, M-1 and M-3 guards are load-bearing.

**Gate caveats (not code):** before overall gate close WP-F must add the plan-mandated `evidence/FIX-LOG.md` and role reports (QA2-05) and resolve the manifest-scope question (QA2-02/04); `DEF-I1.1-005-001` remains open upstream (PR #75) and is correctly not claimed fixed. CR3-01 is a non-blocking test-only write-scope note.

**Review validity window:** any later PR commit must be **docs-only evidence** (under `docs/…/evidence/` plus its file-hash bookkeeping). A commit that changes code, contracts, or production assets after `36e7ea8` **voids this review** and requires a fresh G-CR on the new head.

## 14. Known limitations

- Real-client GUI, MSI install, macOS and the five frozen client scenarios were not executed here (G-CLIENT/G-E2E/G-SEC owned); AC verdicts are code-level only.
- Local toolchain is newer than the CI pins; CI does not run the desktop crate, so the CRLF fix is proven locally, not remotely. The CRLF proof is reproducible with the exact worktree described in §0.
- Fixed-duration crate builds ran with `CARGO_TARGET_DIR` on `D:`; no `C:` space pressure was hit. All mutation/restoration `git hash-object` == indexed blob and both worktrees ended clean.
