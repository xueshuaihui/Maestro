# TASK-I0.1-009 — Evidence Summary (implementer, NOT a client gate)

All commands below were actually executed on machine B in worktree
`C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-009`. Timestamps UTC.
No macOS result, client PASS, or GUI install/launch smoke test is claimed here
(DOC-044 §7-8). Counts and hashes are the re-measured values of the current
fix pass (CR R-1..R-7); earlier rows are kept as history and marked so.

| # | Command | Exit | Timestamp (UTC) | Note |
|---|---|---:|---|---|
| 1 | `rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal` (RUSTUP_DIST_SERVER=rsproxy.cn) | 0 | 2026-12-05T17:00:59Z | MSVC-host toolchain installed; GNU host failed earlier with `dlltool.exe` missing |
| 2 | `pnpm install --no-frozen-lockfile --registry=https://registry.npmmirror.com` (client-harness) | 0 | 2026-12-05T17:02:15Z | default npm registry timed out; mirror worked |
| 3 | `python scripts/generate-icons.py` | 0 | 2026-12-05T17:04:25Z | 8 icons; `icon.icns` skipped (iconutil unavailable on Windows) |
| 4 | `pnpm test` (via task root wrapper) — historical run | 0 | 2026-12-05T17:04:34Z | superseded by row 21 (10 files / 86 tests at that time) |
| 5 | `pnpm typecheck` | 0 | 2026-12-05T17:04:25Z | `tsc --noEmit` clean |
| 6 | `pnpm lint` | 0 | 2026-12-05T17:04:40Z | ESLint, zero warnings |
| 7 | `cargo +stable-x86_64-pc-windows-msvc test --target x86_64-pc-windows-msvc` — historical run | 0 | 2026-12-05T17:05:30Z | 62 tests at that time; superseded by row 21 (63) |
| 7b | `cargo +stable-x86_64-pc-windows-msvc clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings` | 0 | 2026-12-05T17:07:10Z | clean after fixing pointer comparisons / wildcard patterns |
| 7c | cargo test re-run after clippy fixes | 0 | 2026-12-05T17:07:40Z | 62 passed, 0 failed |
| 8 | `python scripts/validate_evidence.py` | 0 | 2026-12-05T17:06:10Z | evidence package structurally valid; client scenarios NOT_TESTED |
| 9 | `cd docs && python tests/test_task_readiness.py` | 0 | 2026-12-05T17:02:30Z | contract suite |
| 10 | `cd docs && python tests/test_document_contracts.py` | 0 | 2026-12-05T17:02:30Z | contract suite |
| 11 | `cd docs && python tests/test_doc_encoding.py` | 0 | 2026-12-05T17:02:30Z | UTF-8 contract |
| 12 | `cd docs && python tests/test_client_validation_contracts.py` | 0 | 2026-12-05T17:02:30Z | client-validation contract |
| 13 | `git diff --name-only e48b655... -- docs/spikes/i0.1/TASK-I0.1-001/` | 0 (empty) | 2026-12-05T17:02:19Z | see `zero-diff-attestation.txt`; tree `f1042d8e387456b3e3201bcb265101594e527333` |
| 14 | `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc pnpm build:win` — historical, superseded | 1 | 2026-12-05T17:11:28Z | historical record only: release exe built but NSIS bundling failed downloading `nsis-3.13.zip` (`peer closed connection without sending TLS close_notify`); NSIS 3.13 is now preinstalled and rows 18/22 exit 0 |
| 15 | `./target/release/maestro-spike-harness.exe --print-build-info` — historical CLI smoke | 0 | 2026-12-05T17:11:50Z | historical record only: showed the pre-CR `git_sha`; see row 24 for the current value. CLI smoke is never a client gate |
| 16 | `python client-harness/scripts/validate_evidence.py` | 0 | 2026-12-05T17:09:40Z | evidence package valid; client scenarios NOT_TESTED |
| 17 | four `docs/tests/test_*.py` after removing generated `node_modules`/`dist`/`target`/icons | 0 each | 2026-12-05T17:13:30Z | clean-tree contract pass; generated files are gitignored and must not be present during encoding/link checks |
| 18 | `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc pnpm build:win` (CR pass 1) | 0 | 2026-12-05 UTC (CR pass) | NSIS 3.13 preinstalled; produced `src-tauri/target/release/bundle/nsis/Maestro Spike Harness I0.1-009_0.1.0_x64-setup.exe` |
| 19 | `./target/release/maestro-spike-harness.exe --print-build-info` (CR pass 1) | 0 | 2026-12-05 UTC (CR pass) | showed `git_sha=89195f7…` for that build; superseded by row 24 |
| 20 | `uninstall.ps1 -SelfTest` / `-DryRun` (CR pass 1) | 0 / 0 | 2026-12-05 UTC (CR pass) | dry run found no HKCU entry at that time |
| 21 | `cargo test --target x86_64-pc-windows-msvc` (RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc) | 0 | 2026-12-05T18:05:30Z | **66 passed; 0 failed; 0 ignored** (CR R-1..R-7 pass) |
| 22 | `pnpm test` · `pnpm typecheck` · `pnpm lint` | 0 · 0 · 0 | 2026-12-05T18:06:37Z | **93 tests passed in 10 files**; `tsc --noEmit` clean; ESLint zero warnings |
| 23 | `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc pnpm build:win` | 0 | 2026-12-05T18:08:18Z | NSIS produced `…/bundle/nsis/Maestro Spike Harness I0.1-009_0.1.0_x64-setup.exe`, **3 372 124 bytes, sha256 `234ed0141ae8855490d48a4e9eeb38021f51996a091c82287b5483041176e2e4`** |
| 24 | `./target/release/maestro-spike-harness.exe --print-build-info` | 0 | 2026-12-05T18:08:34Z | `{"built_at_utc":"2026-12-06T02:11:18+08:00","git_sha":"1d8ce0aca4b960b8295ab014889f73d532a1a06f","git_sha_short":"1d8ce0a","product":"Maestro Spike Harness I0.1-009","version":"0.1.0"}` — `git_sha` = `1d8ce0a`, the head this reference build ran on (the artifact was rebuilt after that commit landed). Reference observation only — the verifier rebuilds on the final PR head so that `git_sha` equals it verbatim. `built_at_utc` is the **commit time** (`git log -1 --format=%cI`), not the wall-clock build time, so it is stable per commit (see `build.rs` note). CLI smoke only, never a client gate |
| 25 | `uninstall.ps1 -SelfTest` | 0 | 2026-12-05T18:05:00Z | `self_test: PASS (4 assertions: quoted UninstallString parsed; quoted InstallLocation normalised; authoritative root has no Programs\ layer; outside/sibling paths refused)` |
| 26 | `uninstall.ps1 -DryRun` (against the real installed app) | 0 | 2026-12-05T18:05:10Z | `install_location: raw='"C:\Users\…\Maestro Spike Harness I0.1-009"' normalized='C:\Users\…\Maestro Spike Harness I0.1-009'`; `dry_run: would start C:\Users\…\Maestro Spike Harness I0.1-009\uninstall.exe args=/S`; nothing was uninstalled or deleted |
| 27 | `install.ps1 -DryRun` | 0 | 2026-12-05T18:05:20Z | prints `installer:` (absolute path), `bundle_id: com.maestro.spike.i0.1-009`, `sha256(installer)=…`, `install_root: %LOCALAPPDATA%\Maestro Spike Harness I0.1-009` |
| 28 | `cmp client-scenario.yaml client-harness/client-scenario.yaml` | 0 (identical) | 2026-12-05T18:04:00Z | both `sha256 b09d026171e2ecc718d7f1f9bbb529f60345157a847e9fef9f31c463ebfe1051`; a superseded-baseline `grep -c` over the product dir returns 0; guarded by a vitest invariant |
| 29 | `git diff --stat e48b655 -- docs/spikes/i0.1/TASK-I0.1-001` · `git status --porcelain docs/spikes/i0.1/TASK-I0.1-001` | 0 (both empty) | 2026-12-05T18:08:34Z | 001 stays untouched (AC-03 hard condition) |

Earlier failed attempts are recorded honestly, not hidden: GNU-host cargo test
failed with `dlltool.exe` missing; the first MSVC build failed on a stale
`../adr/*` resource glob; the second failed because generated icons were absent;
two copied 001 tests initially hard-coded 001 paths/ids and were corrected for
the 009 copy. Rows 21-29 are the current passing results; rows 4, 7, 14, 15 and
18-20 are kept only as history of earlier passes.

## What the CR pass (R-1..R-7) actually changed

- **R-1** `install.ps1` / `uninstall.ps1` treat `%LOCALAPPDATA%\<ProductName>` as
  the authoritative root (`StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"` in the
  generated `installer.nsi`); `Programs\` survives only as a legacy candidate and
  only when the registry `InstallLocation` agrees.
- **R-2** registry strings are normalised (quotes/whitespace stripped) and every
  `GetFullPath` is guarded: an unparsable value is an auditable non-match.
- **R-3** the registry key is `Test-Path`-checked before removal (the NSIS
  uninstaller already deletes it); the flow exits 0 on success.
- **R-4** the root `client-scenario.yaml` is byte-identical to the harness copy
  (both quote `e48b655`), with a vitest sha256 invariant against re-forking.
- **R-5** this file and `result.json` now carry the measured values; every
  GUI-only item is still `NOT_TESTED` (待主桌面 Client Verifier) and macOS stays
  `UNSUPPORTED`.
- **R-6** both scripts exit through a `Fail(code, msg)` helper so the documented
  codes (1/2/3/4 install, 2/3 uninstall) are reachable.
- **R-7** `uninstall.ps1 -SelfTest` asserts four real shapes (quoted
  `UninstallString`, quoted `InstallLocation`, no `Programs\` layer, outside
  paths refused); `install.ps1 -DryRun` is the pure-validation switch.

## Pending independent verifier (never implementer evidence)

- `CLIENT-TASK-I0.1-009-01..04` in `../client-scenario.yaml` on the final PR head SHA.
- NSIS install → SmartScreen manual allow → About/Platform page → uninstall closure;
  screenshots/recordings + sanitized logs exported through the real GUI.
- PR head SHA binding via "Client Gate binding" card (MATCH required).
- `ADR-009` Tech Lead sign-off and TASK-I0.1-008 aggregation.
- macOS end-to-end regression: **UNSUPPORTED** on this host. Dispatcher: machine A
  Orchestrator → independent Client Operation Verifier on this PR head SHA →
  archive `evidence/macos-regression/<run-id>/index.json`; maintainer approval
  required. No PASS may be inferred from the macOS 001 evidence.

## Build status and residual limitation

`pnpm build:win` exits 0 with a per-user NSIS installer at
`src-tauri/target/release/bundle/nsis/Maestro Spike Harness I0.1-009_0.1.0_x64-setup.exe`.
For the `1d8ce0a` build the measured values are: installer sha256
`234ed0141ae8855490d48a4e9eeb38021f51996a091c82287b5483041176e2e4`
(3 372 124 bytes), release exe sha256
`8a68235b110fcd37eefe34c3c50c09c4ad65bbb4b4a6429f6be43de313acc84f`.

Those numbers are **reference observations only, never the binding**. The
installer is gitignored and embeds the commit id, so it is not reproducible
across heads. The client gate instead requires a rebuild on the final PR head so
that `build.git_sha` equals that head **verbatim** (client-scenario 03), the
verifier installs that fresh artifact, records its own installer sha256 and
release exe sha256 in `run-metadata.json`, and checks that the installed copy
hashes identically to the build output it just produced.

This is still **not** a client PASS: the independent verifier must rebuild on
the final PR head, record the installer SHA-256, perform install → SmartScreen
manual allow → first launch → uninstall, and bind the About `git_sha` to that
head SHA through the Client Gate binding card (MISMATCH invalidates the run).
Until then AC-01/AC-04 stay NOT_TESTED. The docs contract suites pass on a clean
tracked-file export; gitignored `node_modules`/`target`/generated icons must be
absent during those checks.

## Client Gate run (round 2, head cb77792)

Independent `client_operation_verifier` on the main desktop, run
`evidence/verifier/round-20261205T191642Z/` (22 screenshots, 26 logs,
`run-metadata.json`). The verifier did not rebuild the installer: it uninstalled
the old copy, installed the artifact with sha256 `59b1e4fb…` (3 373 720 B) built
from `cb77792`, and re-checked that sha256 before installing.

| Scenario | AC | Result | Key observation |
|---|---|---|---|
| 009-01 | AC-01 | **PASS** (host caveat) | real first install → title `Maestro Spike Harness — TASK-I0.1-009`, `Build: 0.1.0 (cb77792)`, bundle id, About `git_sha=cb7779…`; SmartScreen NOT_TRIGGERED (`/S` silent, not recorded as allowed) |
| 009-02 | AC-02 | **PASS** (1 BLOCKED sub-step) | 009 adapter registered (`rejected: 0`); Run 02 = `HARNESS_OBSERVED` + real `--print-build-info` JSON + `exit=0`; 002 fixture = `ADAPTER_UNAVAILABLE`; invalid manifest = `MANIFEST_INVALID at scenarios[0].ui_steps`; logs 200/200 lines carry `correlation_id=`, 0 plaintext home paths. `MANIFEST_NOT_FOUND` **BLOCKED**: the Windows file dialog itself refuses a non-existent file name, so the app never receives the path |
| 009-03 | AC-03 | **PASS** | four self-test probes real PASS (`dead_pid alive=false`, `state=PARENT_ALIVE`); provenance `baseline=e48b655…`, `diff exit 0 (files 0)`, tree `f1042d8e…`, attestation; regression = backend `UNSUPPORTED`; binding **MATCH** |
| 009-04 | AC-04 | **PASS** | real uninstall removed the directory, the HKCU Uninstall entry and the Start-menu shortcut, 0 residual processes; second run idempotent `not installed` exit 0 |

Build identity: build exe `31257e3c…`, installed exe `46ba55b0…` (exactly 3 bytes
differ: the bundler rewrites `TAURI_BUNDLE_TYPE_VAR_UNK` → `_NSS`; same length),
installed `--print-build-info.git_sha = cb77792` = verified head, binding MATCH.

Environment caveat: on this host a default launch renders a blank content area
(no `--type=renderer` in the WebView2 tree); every interactive step ran with the
host-level `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--no-sandbox`. The installer
was sha256-verified and never modified. macOS end-to-end regression stays
**UNSUPPORTED**.

The earlier round `round-20261205T182342Z` (head `fd13cc9`, AC-02/AC-03 FAIL) is
retained unchanged as history; its findings were fixed in `cb77792`.
