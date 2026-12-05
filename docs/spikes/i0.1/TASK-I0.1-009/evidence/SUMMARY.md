# TASK-I0.1-009 — Evidence Summary (implementer, NOT a client gate)

All commands below were actually executed on machine B in worktree
`C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-009`. Timestamps UTC.
No macOS result, client PASS, or installer smoke test is claimed here.

| # | Command | Exit | Timestamp (UTC) | Note |
|---|---|---:|---|---|
| 1 | `rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal` (RUSTUP_DIST_SERVER=rsproxy.cn) | 0 | 2026-12-05T17:00:59Z | MSVC-host toolchain installed; GNU host failed earlier with `dlltool.exe` missing |
| 2 | `pnpm install --no-frozen-lockfile --registry=https://registry.npmmirror.com` (client-harness) | 0 | 2026-12-05T17:02:15Z | default npm registry timed out; mirror worked |
| 3 | `python scripts/generate-icons.py` | 0 | 2026-12-05T17:04:25Z | 8 icons; `icon.icns` skipped (iconutil unavailable on Windows) |
| 4 | `pnpm test` (via task root wrapper) | 0 | 2026-12-05T17:04:34Z | 10 files / 86 tests passed |
| 5 | `pnpm typecheck` | 0 | 2026-12-05T17:04:25Z | `tsc --noEmit` clean |
| 6 | `pnpm lint` | 0 | 2026-12-05T17:04:40Z | ESLint, zero warnings |
| 7 | `cargo +stable-x86_64-pc-windows-msvc test --target x86_64-pc-windows-msvc` | 0 | 2026-12-05T17:05:30Z | 62 tests passed (platform, daemon, discovery, provenance, redaction) |
| 7b | `cargo +stable-x86_64-pc-windows-msvc clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings` | 0 | 2026-12-05T17:07:10Z | clean after fixing pointer comparisons / wildcard patterns |
| 7c | cargo test re-run after clippy fixes | 0 | 2026-12-05T17:07:40Z | 62 passed, 0 failed |
| 8 | `python scripts/validate_evidence.py` | 0 | 2026-12-05T17:06:10Z | evidence package structurally valid; client scenarios NOT_TESTED |
| 9 | `cd docs && python tests/test_task_readiness.py` | 0 | 2026-12-05T17:02:30Z | contract suite |
| 10 | `cd docs && python tests/test_document_contracts.py` | 0 | 2026-12-05T17:02:30Z | contract suite |
| 11 | `cd docs && python tests/test_doc_encoding.py` | 0 | 2026-12-05T17:02:30Z | UTF-8 contract |
| 12 | `cd docs && python tests/test_client_validation_contracts.py` | 0 | 2026-12-05T17:02:30Z | client-validation contract |
| 13 | `git diff --name-only e48b655... -- docs/spikes/i0.1/TASK-I0.1-001/` | 0 (empty) | 2026-12-05T17:02:19Z | see `zero-diff-attestation.txt`; tree `f1042d8e387456b3e3201bcb265101594e527333` |
| 14 | `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc pnpm build:win` | 1 | 2026-12-05T17:11:28Z | release exe WAS built (`target/release/maestro-spike-harness.exe`); NSIS bundling failed downloading `nsis-3.13.zip` — `io: peer closed connection without sending TLS close_notify` |
| 15 | `./target/release/maestro-spike-harness.exe --print-build-info` | 0 | 2026-12-05T17:11:50Z | `{"product":"Maestro Spike Harness I0.1-009","version":"0.1.0","git_sha":"e48b655...","git_sha_short":"e48b655","built_at_utc":"2026-12-06T00:51:31+08:00"}` — CLI smoke only, not a client gate |
| 16 | `python client-harness/scripts/validate_evidence.py` | 0 | 2026-12-05T17:09:40Z | evidence package valid; client scenarios NOT_TESTED |
| 17 | four `docs/tests/test_*.py` after removing generated `node_modules`/`dist`/`target`/icons | 0 each | 2026-12-05T17:13:30Z | final clean-tree contract pass; generated files are gitignored and must not be present during encoding/link checks |

Earlier failed attempts are recorded honestly, not hidden: GNU-host cargo test
failed with `dlltool.exe` missing; the first MSVC build failed on a stale
`../adr/*` resource glob; the second failed because generated icons were absent;
two copied 001 tests initially hard-coded 001 paths/ids and were corrected for
the 009 copy. Final commands 4–7 above are the passing results.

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

## Build limitation to verify

The release Tauri exe builds on MSVC; NSIS packaging was **blocked** by the
environment: the bundler downloads `nsis-3.13.zip` from
`https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip`
and the connection closes without TLS close_notify (no local `makensis`, no
working proxy). This is not a client PASS. The verifier must retry bundling
with network access or a preinstalled NSIS, then perform install → first launch
→ uninstall and record `client_build_id`, version, installer SHA-256 and
OS/runtime profile. Without that, AC-01/AC-04 stay NOT_TESTED.
