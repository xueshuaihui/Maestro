# G-CLIENT Independent Client Operation Verifier — TASK-I1.1-010 / PR #88 — round 20261212-final

## Verdict: PASS

Exactly two frozen scenarios — `CLIENT-TASK-I1.1-010-01` (AC-01) and `CLIENT-TASK-I1.1-010-02` (AC-02) — were executed against the **real Maestro Desktop Client GUI** freshly built from the exact PR #88 head `7b77d065072bee130e697e4e49b378cf4a2db9e2`. All 14 recorded steps are PASS, 0 FAIL. No third scenario was executed. No mock, API-only, CLI-only or screenshot-review substitution was used; every scenario step was an AX `AXPress` actuation on the real GUI backed by the real bridge → supervisor → `maestro-desktop --daemon` process. Earlier client evidence (`verifier/round-20261212/`, head `008ca114163b5dbe15d274f234ca5e067446c4be`) is invalid and was not reused. No source was modified; no commit or merge was made.

## Identity / environment (GUI preconditions)

| Field | Value |
|---|---|
| tested_commit_sha | `7b77d065072bee130e697e4e49b378cf4a2db9e2` |
| PR #88 head / worktree HEAD | identical (`git rev-parse HEAD` in `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010`) |
| Head subject | `fix(i1.1-010): tighten causation validation and redaction` |
| Client binary actually tested | `src-tauri/desktop/target/release/maestro-desktop`, freshly rebuilt from this exact head (`pnpm --dir src build` rc=0; `cargo build --release --manifest-path src-tauri/desktop/Cargo.toml` rc=0). Post-ad-hoc-codesign sha256 `dd161413872f26088a12c25c40c82f4d0b28276a19440110d98961921ade0bc9`, 14,112,624 bytes, mtime `2026-12-12T18:54:41+0800`; embedded commit string `7b77d065072bee130e697e4e49b378cf4a2db9e2` verified in binary; frontend asset `index-CMgHMXzx.js`. Local ad-hoc codesign applied only to clear Gatekeeper. |
| GUI Build & Runtime (AX verbatim, `snapshot-S010-01-01-build-runtime.json`) | App `maestro-desktop`; Version `0.1.0`; Build Channel `stable`; **Build ID `6b1d27bd-7b77d06`**; **Commit `7b77d065072bee130e697e4e49b378cf4a2db9e2`** (equals PR head); Contract Version `1.6.0`; Data Source `TAURI_IPC_REAL`; Mock Mode `DISABLED` |
| OS / arch / runtime | macOS 26.6.2 (25G83), x86_64; native Tauri v2 / WKWebView; host Darwin 25.6.0 |
| tester_session_id | `GC-CLIENT-I11010-FINAL-20261212T185500Z-33554` (`tester-session-id.txt`) |
| Session start / end (UTC) | `2026-12-12T10:54:47Z` / `2026-12-12T10:57:29Z` |
| Client PID | `34508` (real GUI process; stdout/stderr captured to `logs/client-stdout.raw.log` / `logs/client-stderr.raw.log`) |
| GUI automation method | AXUIElement read + `AXUIElementPerformAction(kAXPressAction)` via Swift `axctl` helper; screenshots via `screencapture -x`. No System Events / CGEventPost. |
| Log baseline | Client stdout 1 line at launch (baseline STOPPED `system.getStatus`), daemon stdout 0 lines; final 154 client / 89 daemon lines after cleanup. |
| Log schema / causation | `maestro.log/1.6.0`; causation tokens `cause-<stage>-<16hex>` (e.g. `cause-command-b811e56182c544ad`), additive to contract 1.6.0. |

## Frozen scenario results (expected / actual / pass/fail)

Full per-step expected/actual with raw IPC JSON is in `logs/scenario-steps.ndjson`; complete GUI AX snapshots are in `logs/snapshot-*.json`. `state/cid/cause/iid/pid/hb/os_daemons` below are abridged from those records.

### CLIENT-TASK-I1.1-010-01 (AC-01)

| Step | GUI action | Expected | Actual (abridged) | Result |
|---|---|---|---|---|
| S010-01-01 | AXPress `Dev / Diagnostics`, read GUI Build & Runtime | Commit==PR head, 1.6.0, TAURI_IPC_REAL, DISABLED | Commit `7b77d065…`, Build ID `6b1d27bd-7b77d06`, 1.6.0, TAURI_IPC_REAL, DISABLED; screenshot `S010-01-01.png` | PASS |
| S010-01-00 | AXPress `Start / Reconnect Daemon` (precondition) | real `--daemon` RUNNING; UI PID == sole OS PID | RUNNING `cid-…18`, iid `inst-8861-78bac13ce63fa485`, PID 34913, `os_daemons=[34913]` | PASS |
| S010-01-02 | AXPress `Invoke system.getStatus` | same unique cid in Daemon Health and raw IPC JSON; causation/log_schema present | UI cid == IPC cid `cid-18f07c5d64b1edc8-1a`, `cause-command-b811e56182c544ad`, schema `maestro.log/1.6.0`; screenshot `S010-01-02.png` | PASS |
| S010-01-03-refresh | AXPress `Refresh Health` | fresh cid; UI==IPC; RUNNING with one real daemon | `cid-18f07c5e17f276a0-1d`, PID 34913, one daemon; screenshot `S010-01-03-refresh.png` | PASS |
| S010-01-03-reconnect | AXPress `Start / Reconnect Daemon` | new cid/iid/PID; UI==IPC; UI PID == OS PID | `cid-18f07c5efcaf5920-21`, iid `inst-88bd-7bc6282108830432`, PID 35005, `[35005]`; screenshot `S010-01-03.png` | PASS |
| S010-01-04 | Sanitize logs and reconcile every GUI-operation cid | each cid in UI, raw JSON, client stdout and daemon stdout with matching causation; no token | all frozen cids reconciled (see below); screenshot `S010-01-04.png` | PASS |
| S010-01-cleanup | AXPress `Shutdown Daemon` | STOPPED; publication stopped=true; no orphan daemon | STOPPED, shutdown cid `cid-18f07c5f9c1adf20-24`, `stopped=True`, `os_daemons=[]` | PASS |

### CLIENT-TASK-I1.1-010-02 (AC-02)

| Step | GUI action | Expected | Actual (abridged) | Result |
|---|---|---|---|---|
| S010-02-00 | AXPress `Start / Reconnect Daemon` (precondition) | same head, Mock DISABLED, real daemon RUNNING | RUNNING PID 35126, `[35126]`, Commit `7b77d065…` | PASS |
| S010-02-01 | AXPress `Invoke system.getStatus` + `Refresh Health` | fresh cid in Daemon Health and raw IPC JSON | `cid-18f07c624ba6dd70-30` both sides, RUNNING; screenshot `S010-02-01.png` | PASS |
| S010-02-02 | AXPress `Inject Failing Migration` + `Run Injected Migrate` | real failure code; scratch diagnostics DB target | `Last Injection Code=DB_MIGRATION_FAILED`, target `…/diagnostics/failure-injection.db`, marker `…unstartable`; screenshot `S010-02-02.png` (real SQL syntax error visible in raw JSON) | PASS |
| S010-02-03 | AXPress `Refresh Injection Status` + read-only DB probe | failure persists from real scratch DB; main DB untouched | marker contains `DB_MIGRATION_FAILED`; scratch sha256 `89a2318c…8362`; `main_exists=false`; screenshot `S010-02-03.png` | PASS |
| S010-02-04 | Export sanitized client/daemon/host logs + Last IPC response; run deterministic secret scan | zero hits for exact token, credential KV, long hex, private key, private reasoning | `total_hits=0`, `verdict=PASS`; screenshot `S010-02-04.png` | PASS |
| S010-02-05 | AXPress `Start / Reconnect Daemon` (recovery) | real daemon RUNNING again with fresh reconciled cid | `cid-18f07c651deab8b8-3d`, PID 35291, UI==IPC; screenshot `S010-02-05.png` | PASS |
| S010-02-cleanup | AXPress `Shutdown Daemon`; final sanitize/scan + DB probe | STOPPED, no orphan, main DB untouched, final scan zero hits | STOPPED, `os_daemons=[]`, `main_exists=false`, final `total_hits=0` | PASS |

The real failure stimulus was the GUI `Inject Failing Migration` / `Run Injected Migrate` buttons against the daemon's fixed scratch DB — no mock, no CLI, no direct DB write by the verifier.

## cid / causation reconciliation and log sanitization

- `logs/cid-reconciliation.json`: 18 UI-observed cids. Every cid observed while a daemon was RUNNING appears in both sanitized client stdout and daemon stdout (typically 4 client lines + 3 daemon lines), with an identical `causation_id` set on each side (`causation_stable_across_logs=true`). The frozen-operation cids are `cid-18f07c5d0a80e0e8-18`, `cid-18f07c5d64b1edc8-1a`, `cid-18f07c5e17f276a0-1d`, `cid-18f07c5efcaf5920-21`, `cid-18f07c619b0da2f0-2c`, `cid-18f07c624ba6dd70-30`, `cid-18f07c62fef41078-32`, `cid-18f07c63588d6580-35`, `cid-18f07c640bddd890-38`, `cid-18f07c64657aeaa0-39`, `cid-18f07c651deab8b8-3d` — all with 4 client + 3 daemon hits and stable causation. STOPPED-baseline / post-shutdown status cids appear only in client stdout (no daemon process existed at that moment), as expected.
- Sanitized copies: `logs/client-stdout.sanitized.log`, `logs/client-stderr.sanitized.log`, `logs/daemon-stdout.sanitized.log` (daemon/Host/Attempt lines are the `[maestro-daemon]` lines in client stdout). Raw captures retained as `*.raw.log`.
- All evidence copies redact the runtime token; only `[REDACTED]` `daemon.json` copy archived (`logs/daemon-json-redacted.txt`) with token SHA-256 `b4895f4e3e1a506d615dcccb741b8350215e21c0c127c3bced7f4738d40ab430` (length 32). Plaintext token was never written to any evidence file.

## Secret scan (AC-02)

- Final `scan_id=SCAN-TASK-I1.1-010-20261212T105709Z`, `at_utc=2026-12-12T10:57:09Z`; `tested_commit_sha=7b77d065072bee130e697e4e49b378cf4a2db9e2`.
- Scope (5 files): three sanitized logs + `logs/ui-last-ipc-responses.ndjson` + `logs/ui-visible-text.txt`.
- Rules: R1 exact runtime token; R2 32+ hex credential (allowlist: public PR head SHA and token SHA-256 digest); R3 token/secret/password/api_key/credential/authorization/bearer/private_reasoning KV; R4 PEM private key; R5 private reasoning marker.
- Result: `total_hits=0`, `verdict=PASS`, zero findings (`logs/secret-scan.json` / `.txt`).

## Deviations / limitations (transparent disclosure)

1. Only the available macOS native GUI host was exercised. Windows 10/11 x64 WebView2 is outside this G-CLIENT round's scope; no substitution was attempted.
2. A stale STOPPED publication from an earlier run existed at baseline (Instance ID `inst-6741-588a8460c13de7e2`, PID 26433, heartbeat stale). It was preserved, not deleted; tokens redacted. No OS daemon was running at baseline or at final cleanup.
3. Build & Runtime field values were read verbatim via AX into `logs/snapshot-S010-01-01-build-runtime.json`; the `S010-01-01.png` viewport shows Dev/Diagnostics and Daemon Health, with Build & Runtime below the fold. A supplementary scrolled view was not required because AX exposed all fields.
4. Ad-hoc codesigning was applied to the freshly built local binary to clear Gatekeeper; no source file was modified, no commit/merge made, git HEAD remains `7b77d065…`.
5. The client GUI process was still alive at the end of verification (PID 34508) with its real daemon shut down via GUI; no orphan `maestro-desktop --daemon` remained (`final_os_daemons=[]`).

## Evidence artifact refs (all under `tests/evidence/TASK-I1.1-010/verifier/round-20261212-final/`)

- Report/session: `SUMMARY.md`, `tester-session-id.txt`, `logs/session-metadata.txt`, `logs/session-start-utc.txt`, `logs/session-end-utc.txt`, `logs/final-facts.json` / `.txt`, `logs/evidence-inventory.txt`, `logs/actions.log`, `logs/s01-final-run.log`, `logs/s02-final-run.log`.
- Build identity: `logs/frontend-build.log`, `logs/build-exact-head.log`, `logs/build-identity.txt`.
- Steps/snapshots: `logs/scenario-steps.ndjson`, `logs/snapshot-*.json`.
- Logs/reconciliation: `logs/client-stdout.raw.log`, `logs/client-stderr.raw.log`, `logs/client-stdout.sanitized.log`, `logs/client-stderr.sanitized.log`, `logs/daemon-stdout.sanitized.log`, `logs/cid-reconciliation.json`.
- Security/DB: `logs/secret-scan.txt` / `.json`, `logs/daemon-json-redacted.txt`, `logs/ui-last-ipc-responses.ndjson`, `logs/ui-visible-text.txt`, `logs/db-probe-before-injection.json`, `logs/db-probe-after-failure.json`, `logs/db-probe-final.json`.
- Screenshots: `screenshots/S010-01-01.png`, `S010-01-02.png`, `S010-01-03-refresh.png`, `S010-01-03.png`, `S010-01-04.png`, `S010-02-01.png`, `S010-02-02.png`, `S010-02-03.png`, `S010-02-04.png`, `S010-02-05.png`.
- Reproducible GUI driver scripts: `scripts/axctl.swift` / `axctl`, `scripts/gcx.py`, `scripts/launch_client.py`, `scripts/run01.py`, `scripts/run02.py`, `scripts/sanitize_and_reconcile.py`, `scripts/export_ui_text.py`, `scripts/secret_scan.py`, `scripts/db_probe.py`.
