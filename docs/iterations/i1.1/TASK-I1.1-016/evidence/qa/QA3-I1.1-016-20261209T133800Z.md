# QA3 Report — TASK-I1.1-016 (Independent QA Verifier, round 3, G-AUTO / G-INT)

| Item | Value |
|---|---|
| QA ID (`qa_id`) | `QA3-I1.1-016-20261209T133800Z` |
| Role | QA Verifier, round 3 — independent; not the implementer, not round 2's verifier |
| Task | `TASK-I1.1-016` — Desktop/DB Diagnostics wiring and command contract (D3) |
| PR | #74 — https://github.com/xueshuaihui/Maestro/pull/74 |
| `tested_head_sha` | `36e7ea8709b672f01394f798d203f07ef3d4497c` (== PR head == CI run head) |
| Base | `1bb58d2648b8027211aa09ad58378acea6a411df` (`origin/main`, merge-base verified) |
| Worktree | `C:/Users/xuesh/.maestro/worktrees/w-qa3` (detached at tested SHA; `git status --porcelain` empty before and after) |
| Report generated | 2026-12-09T13:38:00Z (2026-12-09T21:38:00+08:00) |
| CI run | https://github.com/xueshuaihui/Maestro/actions/runs/48304818480 (`headSha = 36e7ea8…`, `conclusion = success`) |
| Logs | `C:/Users/xuesh/.maestro/scratch/i1.1-016-verify/qa3/` (all `qa3-*.log`) |
| Build dirs | `D:/maestro-build/qa3-root`, `D:/maestro-build/qa3-desktop`, `D:/maestro-build/qa3-cold` (never on `C:`) |

## Verdict (QA-owned gates)

| Gate | Method | Verdict |
|---|---|---|
| `G-AUTO` | automated_unit_lint_typecheck | **PASS** |
| `G-INT` | integration_contract_regression | **PASS** |
| **Overall (QA-owned gates only)** | | **PASS** — QA2-01 CLOSED; QA-01..QA-05 CLOSED |

`TC-105` / real-client operation was **NOT JUDGED** here — it is the client operation verifier's gate (DOC-044 V1.9.2).

## Environment

- Windows 10.0.26200 x86_64, 12 logical cores, `core.autocrlf=true`.
- Local Node **22.23.4** / pnpm **12.26.0** / rustc **1.100.1** (CI pins Node 22.23.4 / pnpm 12.5.1 / rustc 1.98; CI is authoritative for the jobs it runs).
- Python 3.13.14; local GNU target `x86_64-pc-windows-gnu` with `C:/msys64/mingw64/bin` (gcc/dlltool/windres) on `PATH`.
- **CRLF census on the tested checkout** (proves the condition QA2-01 was about):
  `src-tauri/desktop/src/lib.rs` = 39,110 B, **988 CRLF / 0 bare LF**;
  `src-tauri/desktop/src/client.rs` = 32,611 B, **831 CRLF / 0 bare LF**.
- `C:` had 3.1 GB free at start (2.8 GB at end); every cargo invocation used `CARGO_TARGET_DIR` on `D:`.
- One environment artefact (not a repo defect): running two cargo builds concurrently produced `rustc-LLVM ERROR: out of memory` on `tauri-utils`; the affected run was discarded and re-executed serially (log `qa3-desktop-test.log` holds the clean, final run).

## Command table (cwd, exit, tail)

| # | Command | cwd | Exit | Tail / note |
|---|---|---|---|---|
| 1 | `pnpm install --frozen-lockfile --dir src` | repo root | **0** | `Lockfile is up to date, resolution step is skipped`; `git status` clean after (lockfile untouched) |
| 2 | `pnpm --dir src run build` | repo root | **0** | `✓ built in 32.14s` (only pre-existing antd `>500 kB` chunk warnings) |
| 3 | `pnpm --dir src run typecheck` | repo root | **0** | `tsc --noEmit` × 3 configs, no diagnostics |
| 4 | `pnpm --dir src run lint` | repo root | **0** | `eslint . --max-warnings 0`, clean |
| 5 | `pnpm test` | `src/` | **0** | `# pass 44 # fail 0` + `ℹ pass 32 ℹ fail 0` = **76 pass / 0 fail** |
| 6 | `pnpm run test:components` | `src/` | **0** | `ℹ tests 32 pass 32 fail 0` |
| 7 | `cargo fmt --check` | `src-tauri/` | **0** | no diff |
| 8 | `cargo clippy --workspace --all-targets -- -D warnings` | `src-tauri/` | **0** | `Finished dev profile … in 46.64s`, clean |
| 9 | `cargo test --workspace` | `src-tauri/` | **0** | **81 pass / 0 fail** (14+4+3+5+50+3+2) |
| 10 | `cargo fmt --check --manifest-path src-tauri/desktop/Cargo.toml` | repo root | **0** | no diff |
| 11 | `cargo clippy --manifest-path src-tauri/desktop/Cargo.toml --all-targets -- -D warnings` | repo root | **0** | `Finished dev profile … in 3m 04s` |
| 12 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml` (**default CRLF checkout**) | repo root | **0** | `test result: ok. **55 passed; 0 failed**; 0 ignored` (was 54/1 at `0c1921c`) |
| 13 | `python tests/test_document_contracts.py` | repo root | **0** | `commands=143 events=60 schema_defs=240 tasks=132 cards=132 requirements=91 tests=108 pages=30` → PASS |
| 14 | `python tests/test_schema_invariants.py` | repo root | **0** | `foreign_key_check []`, `ALL INVARIANT TESTS PASSED` |
| 15 | `python tests/test_i2_contracts.py` | repo root | **0** | `PASS I2.0 task, IPC, event and JSON Schema contracts` |
| 16 | `python tests/test_client_validation_contracts.py` | repo root | **0** | `tasks=132, acceptance_criteria=373, scenarios=373, verification_methods=6, iterations=11` |
| 17 | `python tests/test_doc_encoding.py` | repo root | **0** | `2512 files`, `skipped 250 binary payload(s) by suffix` |
| 18 | `python tests/test_task_readiness.py` | repo root | **0** | `total=132 spec_ready=132 lifecycle_ready=11 lifecycle_claimed=1 lifecycle_completed=14` |
| 19 | `python scripts/lint_sql.py` | repo root | **0** | `lint_sql: PASS (6 file(s))` |
| 20 | `python scripts/check_licenses.py` | repo root | **0** | `PASS (Rust: 7 local members, 21 pinned third-party; node …)` |
| 21 | `python scripts/ci_plan_sync.py` | **LF worktree** @ `36e7ea8` | **0** | `ci_plan_sync: PASS (17 steps mirror ci.yml, cargo.lock digest current)` |
| 22 | `cd docs && sha256sum -c SHA256SUMS.txt` | LF worktree `docs/` | **0** | **505 OK / 0 FAILED**; `iterations/i1.1/TASK-I1.1-016/evidence/IMPLEMENTATION.md: OK` |
| 23 | `docs/FILE_INDEX.txt` count audit | LF worktree | **0 (audit)** | header `File count: 505`; 505 index paths; set-diff vs `SHA256SUMS.txt` = **0 / 0** both directions |
| 24 | `cargo build --manifest-path src-tauri/desktop/Cargo.toml --offline --locked` (fresh `CARGO_TARGET_DIR=D:/maestro-build/qa3-cold`) | repo root | **0** | `Finished dev profile … in 4m 43s`; `maestro-desktop.exe` 231,859,447 B |
| 25 | `gh pr checks 74` | repo root | **0** | **6/6 pass** on run `48304818480` |
| 26 | `gh run view 48304818480` / `gh pr view 74` | repo root | **0** | `headSha = 36e7ea8709b672f01394f798d203f07ef3d4497c`, `success`, PR `OPEN`/`MERGEABLE` |

The LF throwaway worktree was created with `git -c core.autocrlf=false worktree add --detach C:/Users/xuesh/.maestro/worktrees/w-qa3-lf 36e7ea8` (its `lib.rs` = 0 CRLF / 988 bare LF) and removed afterwards (`git worktree prune`; no residue).

## Test totals and delta vs rounds 1 and 2

| Suite | Round 1 (`e99a76e`) | Round 2 (`0c1921c`) | Round 3 (`36e7ea8`) | Δ vs R2 |
|---|---|---|---|---|
| Front-end `pnpm test` (node 44 + components 32) | 76 pass | 76 pass | **76 pass / 0 fail**, exit 0 | 0 |
| Root `cargo test --workspace` | 81 pass | 81 pass | **81 pass / 0 fail**, exit 0 | 0 |
| Desktop `cargo test` (CRLF checkout) | 44 pass | 54 pass / **1 fail**, exit 101 | **55 pass / 0 fail**, exit 0 | **+1 pass, −1 fail** |
| **Total** | **201 pass / 0 fail** | 211 pass / 1 fail | **212 pass / 0 fail** | failure cleared, count unchanged |

## Round-1 finding adjudication (independent)

| ID | R1 severity | Adjudication | Proving assertion / evidence |
|---|---|---|---|
| `QA-01` | LOW (CR `B-1`) | **CLOSED** | Zero *production* `NOT_CONFIGURED`: code scan of `src-tauri/desktop/src/*.rs` finds only comments (`client.rs:643`, `db.rs:24,2542`) and one front-end test that **asserts rejection** (`src/src/ipc.test.ts:333`). Guards: `assert_eq!(health.db_state, "ERROR")` in `client.rs:644, 665, 677, 691, 738, 747`. **Mutation A** (revert `absent()` to `"NOT_CONFIGURED"`) → RED. |
| `QA-02` | LOW (CR `M-3`) | **CLOSED** | `acl_tests::capabilities_allow_only_the_seven_registered_commands` now parses the real `tauri::generate_handler![…]` and each `#[command(rename=…)]` (`lib.rs:955-975`); negative fixture asserts an eighth handler is rejected. **Mutation B** (real 8th handler) → RED with `8 handlers are registered but 7 commands are declared` (`lib.rs:966`). |
| `QA-03` | INFO | **CLOSED (accepted residual D-4)** | Not re-opened; front-end fixtures remain contract-shaped by design, real payload conformance is the Rust schema test + `G-CLIENT`. |
| `QA-04` | INFO | **CLOSED (documented)** | Re-confirmed `.github/workflows/ci.yml:76-82` runs only `cargo fmt --check` / `clippy --workspace` / `test --workspace`; the desktop crate, `pnpm lint`, `test_i2_contracts.py` and the cold build are QA-only and all ran green here. |
| `QA-05` | INFO (environment) | **CLOSED (reproduced artefact)** | After the cargo runs the 7 `src-tauri/desktop/permissions/autogenerated/*.toml` show as modified; `git hash-object` == index blob for **all 7** (`BLOB_EQUAL`); restored with `git checkout --`, final `git status --porcelain` empty. |

## QA2-01 adjudication — **CLOSED**

- **Defect:** the `acl_tests` fixture mutation used an LF-only pattern, so on a CRLF checkout `str::replace` was a no-op and the self-check `assert_ne!` panicked (54 pass / 1 fail, exit 101 at `0c1921c`).
- **Fix at head:** `2482823` adds `let lib_rs = lib_rs.replace("\r\n", "\n");` before the fixture mutations (`src-tauri/desktop/src/lib.rs:962`).
- **Proof on the exact CRLF checkout (988 CRLF / 0 bare LF):** `cargo test --manifest-path src-tauri/desktop/Cargo.toml` → **exit 0, 55 passed / 0 failed**, including `acl_tests::capabilities_allow_only_the_seven_registered_commands ... ok`.
- **The fix did not neuter the guard:** Mutation B registers a real eighth handler and the same test goes RED (`src\lib.rs:966: generate_handler! must register exactly the seven contract commands: "8 handlers are registered but 7 commands are declared"`). No assertion was weakened or `#[ignore]`d (diff of `2482823` = 5 added lines: 4 comment lines + 1 normalisation).
- **QA2-03** (evidence truth) is therefore **resolved**: `IMPLEMENTATION.md:418` now records 55/0 on the CRLF fixture and `:419` records 55/0 on the LF fixture.

## Mutation table (scratch edits, all restored; `git hash-object` == index blob)

| # | Mutation | Command | Exit | Failure evidence |
|---|---|---|---|---|
| A | `client.rs` `absent()` `db_state "ERROR"` → `"NOT_CONFIGURED"` | `cargo test … --lib client::tests::tc043_no_publication_is_disconnected_without_inventing_fields` | **101 (expected red)** | `panicked at src\client.rs:644:9: assertion left == right failed`; `client.rs BLOB_EQUAL_INDEX` |
| B | real 8th handler added to `generate_handler!` + `#[tauri::command(rename="db.extra")] async fn db_extra()` | `cargo test … --lib acl_tests::capabilities_allow_only_the_seven_registered_commands` | **101 (expected red)** | `panicked at src\lib.rs:966:18: generate_handler! must register exactly the seven contract commands: "8 handlers are registered but 7 commands are declared"`; `lib.rs BLOB_EQUAL_INDEX` |
| C | `db.rs` `recover_stale_processing` made a no-op (`return;` first statement) | `cargo test … --lib db::tests::tc043_stale_processing_rows_become_retryable_after_startup_recovery` | **101 (expected red)** | `panicked at src\db.rs:2517:9: assertion left == right failed; left: "processing", right: "unknown"`; `db.rs BLOB_EQUAL_INDEX` |

After the mutations `git status --porcelain` was clean (only the pre-existing QA-05 toml artefacts, restored).

## Contract / integration checks (G-INT)

- `contracts/commands.yaml` `contract_version: 1.5.0`, **143 commands** (+4, 0 removed/renamed); new entries `db.getStatus` (read-only) / `db.migrate` / `db.backup` / `db.restore` (`mutating: true`, `idempotency_required: true`).
- `contracts/events.yaml` `contract_version: 1.5.0`, 60 events (unchanged count).
- `contracts/ipc.schema.json` title `Maestro IPC Contract 1.5.0`, `$defs` = **240**; `git diff base..HEAD -- contracts/` deletions are exactly the three version strings (`1.4.0`×2, ipc title `1.2.0`) — **additive-only confirmed**.
- Alignment: `src-tauri/desktop/src/lib.rs:568` asserts `contract_version == "1.5.0"`; `build.rs` extracts the title from the schema; `capabilities/system-ipc.json`, `permissions/system-ipc.toml`, `permissions/autogenerated/*.toml` (7), `build.rs` `AppManifest.commands` and `src/src/shared/api/ipc.ts:10-18` `ALLOWED_COMMANDS` all list the same 7 commands.
- Forbidden-path diff vs base (`src-tauri/crates/**`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `migrations/**`, `tauri.conf.json`, `src/package.json`, `src/pnpm-lock.yaml`, `docs/tasks/tasks.yaml`): **empty**.
- Existing system commands: `system.getStatus` / `getVersion` / `shutdown` definitions unchanged; root workspace suite (81 tests, incl. IPC envelope/golden tests) green.

## Findings

| ID | Severity | Status | Note |
|---|---|---|---|
| `QA3-01` | **INFO** | open (carried over, not gate-flipping) | QA2-02 still stands at this docs-only head: `docs/SHA256SUMS.txt` / `docs/FILE_INDEX.txt` = **505** entries, including the superseded capture round (167 `.json`, 8 `.db`, 4+4 `.db-wal`/`.db-shm`, 5 `.log`, 24 `.py`), while `FILE_INDEX.txt`'s own header says run outputs/payloads are excluded. The manifest is internally consistent (505/505 `OK`) and `ci_plan_sync` is PASS, so `G-INT` evidence requirements are met; the scope/governance question (curated count ≈272) is for the review/orchestration side. |
| `QA3-02` | **MINOR** | open (carried over) | QA2-05: plan-mandated `evidence/FIX-LOG.md` (and `evidence/reviews|qa|security/`, `evidence/result.json`) still absent; `IMPLEMENTATION.md` "Attempt 3" now records the fix, but the plan-named artefact does not exist. Not gate-flipping for QA-owned gates. |
| `QA3-03` | **INFO** | open (carried over) | QA2-04: `tests/test_doc_encoding.py` excludes `.db/.db-wal/.db-shm` (guard-scope relaxation made for the capture archive); `FILE_INDEX.txt` header scope stale. |

No new BLOCKER/MAJOR found in the QA-owned scope.

## Known limitations

- `TC-105` and all real GUI/Diagnostics behaviour were **not** exercised (client verifier's gate).
- `macOS` remains **NOT_TESTED** (no host/runner); accepted residual, not re-opened.
- Local toolchain differs from CI pins; CI covers only the root workspace.
- Mutation runs are destructive by design; every file was restored and blob-verified, final tree clean.

## Validity statement

A **code** commit after `36e7ea8709b672f01394f798d203f07ef3d4497c` voids this report and requires the full matrix to be re-run on the new head. Docs-only evidence commits are acceptable only if they touch nothing under `src-tauri/`, `src/`, `contracts/`, `tests/`, `scripts/` and `migrations/`.
