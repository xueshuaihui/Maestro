# TASK-I0.1-001 — Spike evidence summary

- Task: `TASK-I0.1-001` (Tauri v2 desktop shell + real-client Scenario Harness)
- Author of this package: **Desktop Implementer** (not the client verifier)
- Machine: macOS 26.6.2 (25G83), x86_64, Intel; no Apple Silicon evidence
- Build under test: `dbaaff7` (`git_sha_short=dbaaff7`, built_at_utc `2026-12-05T09:01:25Z`)
- Overall `status` in `result.json`: **NOT_TESTED** — the independent
  `client_operation_verifier` has not executed `CLIENT-TASK-I0.1-001-01..04` yet.

## 1. Problem

I0.1 needs a real Tauri desktop client that can be installed on the first OS,
perform a close-to-tray / tray-menu / daemon / explicit-quit lifecycle, and load
other tasks' Scenario Manifests while showing real results, errors and redacted
logs. AC-01..04 are all real-window claims, so automated tests alone cannot
close them.

## 2. Method

1. Self-contained pnpm project in `spikes/i0.1/TASK-I0.1-001/` with the three
   frozen card commands, plus Rust unit tests and a real `.app` build.
2. Tauri v2 shell: `CloseRequested → hide`, tray menu with exactly three items,
   app menu About/Quit routed through the frontend, explicit quit path.
3. Daemon: same binary with `--daemon`, spawned at app start, heartbeat every
   second, self-exit when the parent disappears.
4. Scenario Loader with per-task adapters; only TASK-I0.1-001 is registered, so
   other tasks must resolve to `ADAPTER_UNAVAILABLE`.
5. All automated gates executed, then the app was built, installed into
   `~/Applications`, launched, and observed (implementer smoke only).

## 3. Results — commands and exit codes (measured)

| # | Command (cwd = `<repo>/docs`) | Exit | Observed |
|---|---|---|---|
| 1 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 test` | **0** | 6 files, 38 tests passed (vitest, no cargo) |
| 2 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 lint` | **0** | eslint, 15+ files, 0 errors / 0 warnings |
| 3 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 typecheck` | **0** | tsc --noEmit, strict |
| 4 | `cargo test --offline --manifest-path spikes/i0.1/TASK-I0.1-001/src-tauri/Cargo.toml` | **0** | 21 Rust tests passed |
| 5 | `cargo build --offline --manifest-path …/src-tauri/Cargo.toml` | **0** | dev profile binary |
| 6 | `pnpm --dir … tauri build --debug` | **0** | `.app` 36.8 MiB, signed `-` |
| 7 | `pnpm --dir … build` (release, `pnpm icons && tauri build`) | **0** | `.app` 4.84 MiB |
| 8 | `bash spikes/i0.1/TASK-I0.1-001/scripts/install.sh` | **0** | installed to `~/Applications`, fingerprint printed |
| 9 | `python3 spikes/i0.1/TASK-I0.1-001/scripts/validate_evidence.py` | **0** | this package only |

Artifact identity:

```
bundle:        src-tauri/target/release/bundle/macos/Maestro Spike Harness I0.1-001.app
installed:     /Users/xuesh/Applications/Maestro Spike Harness I0.1-001.app
bundle_id:     com.maestro.spike.i0.1-001        (production app: com.maestro.desktop, untouched)
architecture:  Mach-O thin x86_64
codesign:      adhoc, TeamIdentifier not set, flags 0x10002(adhoc,runtime)
notarization:  skipped (no APPLE_ID/APPLE_PASSWORD/APPLE_TEAM_ID or API key) — Tauri warning recorded
binary sha256: c0c4f1ca1f1b8526ffd0247821dc496d9dbe50b9b48b4172f93fcbf20ec588dc
fingerprint:   {"built_at_utc":"2026-12-05T09:01:25Z","git_sha":"dbaaff7d79a91e276010f5a810208342ce14ebc7","git_sha_short":"dbaaff7","version":"0.1.0"}
```

The evidence commit sits on top of `dbaaff7` and touches only
`README.md`, `adr/`, `evidence/` and `scripts/`. The delta
(`git diff --stat dbaaff7..HEAD`) contains no application source, so the built
artifact corresponds to the code at `dbaaff7`.

## 4. What was actually observed in the real window (implementer smoke)

Verified — process/OS level:

- `open` on the installed `.app` started pid 45695; a second process
  `--daemon --data-dir … --parent-pid 45695` (pid 45718) appeared within 5 s.
- `heartbeat.json` contained `{pid:45718, started_at_utc, updated_at_utc, seq,
  correlation_id}` and `seq` advanced while the app ran.
- Killing the daemon (`kill -TERM 45718`) left the app alive and the Diagnostics
  page changed from `RUNNING` to `STOPPED` with the reason
  `process 45718 is not alive; last heartbeat at 2026-12-05T09:03:05Z`
  (screenshot `03-daemon-stopped-after-kill.png`).
  *This exposed a real defect first: the killed daemon stayed a zombie, so the
  page showed `UNKNOWN`. Fixed in `dbaaff7` by `try_wait`-ing the child; the
  screenshot above is from the fixed build.*
- Killing the app (`kill -TERM 45695`) made the daemon exit by itself and log
  `daemon exiting: parent 45695 is gone (now 1) correlation_id=…`.
- The window title, status bar `Build: 0.1.0 (dbaaff7)`, bundle id chip,
  `Daemon: RUNNING · pid=45718` pill and the three nav items were visible
  (screenshot `01-window-diagnostics-running.png`).
- A tray icon matching the app icon was visible in the menu bar
  (screenshot `02-menubar-tray-icon.png`).

NOT verified by the implementer (must be done by the verifier, needs real
mouse/keyboard):

- red button / ⌘W hide-to-tray, tray menu contents and clicks, Show Window,
  Daemon Status navigation, Start Daemon pid change, the three-button quit
  modal and Cancel / Keep running in background / Stop task and quit,
  Scenario Loader file-picker flows, Platform page ↔ ADR comparison.
- Gatekeeper first-launch behaviour for the ad-hoc signed, un-notarized app.
- `osascript … quit` was blocked by macOS Automation permission (-10004), so no
  clean tray-driven quit was performed by the implementer.

## 5. Failures and recoveries recorded during implementation

| Symptom | Command / evidence | Action |
|---|---|---|
| `cargo build` hung at `Updating crates.io index` (>17 min, orchestrator measurement; reproduced as a 5 min stall here) | `cargo build` with no env vars | documented + exported `CARGO_SOURCE_CRATES_IO_REPLACE_WITH=rsproxy-sparse` and `CARGO_SOURCE_RSPROXY_SPARSE_REGISTRY="sparse+https://rsproxy.cn/index/"`; no global config written |
| Some crates absent from the local cache while the mirror download stalled | `cargo fetch --offline` → `failed to download bumpalo v3.20.4 / brotli v9.1.5` | the two local cache dirs (`index.crates.io-*`, `rsproxy.cn-*`) were unioned; all later builds used `CARGO_NET_OFFLINE=true` |
| `tauri build` failed: ``resource path `../client-scenario.yaml` doesn't exist`` | first build, before fixtures existed | created `client-scenario.yaml`, `fixtures/manifests/*`, `adr/*`, then rebuilt (exit 0) |
| `tests/test_doc_encoding.py` failed on binary icons | `AssertionError: not UTF-8: …/src-tauri/icons/icon.png` | icons are now generated by `scripts/generate-icons.py` and git-ignored (`pnpm build` runs `pnpm icons`); no binary is committed |
| Zombie daemon shown as `UNKNOWN` after Kill Daemon | real window screenshot | fixed by reaping in `daemon::status` (`dbaaff7`), re-verified as `STOPPED` |
| `shasum: No such file` inside `install.sh` | `/usr/sbin/shasum` does not exist on this host | switched to `/usr/bin/shasum` |
| `cargo test` reported 3 warnings | unused `mut`, unused consts | cleaned, rebuild warning-free |

## 6. Repository test suites (cwd = `<repo>/docs`, `python3 tests/<name>.py`)

| Suite | Exit (dev tree) | Exit (clean tree¹) |
|---|---|---|
| test_task_readiness | 0 | 0 |
| test_document_contracts | 1 (walks `node_modules/**/*.md`) | **0** |
| test_doc_encoding | 1 (binary icons / `target/`) | **0** |
| test_i2_contracts | 0 | 0 |
| test_agent_orchestration_contracts | 0 | 0 |
| test_bootstrap_assignments | 0 | 0 |
| test_schema_invariants | 0 | 0 |
| test_client_validation_contracts | 0 | 0 |
| test_git_collaboration_contract | 0 | 0 |
| test_main_branch_claim_protocol | 0 | 0 |
| test_hosting_profile | 0 | 0 |
| test_project_launch_gates | 0 | 0 |
| test_i0_1_evidence | 1 | 1 (expected: needs all seven tasks) |

¹ Clean tree = `node_modules/`, `dist/`, `src-tauri/target/`, `src-tauri/gen/`,
`src-tauri/icons/` temporarily moved away (all are git-ignored). Both suites
returned 0: `PASS UTF-8 strict decode: 354 files` and
`PASS: document contracts, traceability, task graph, page map, local links and prototype syntax`.

No repository test was modified, and no evidence directory of another task was
created.

## 7. Limitations

1. Independent client verification has **not** run: every client scenario is
   `NOT_TESTED`; this package cannot and does not claim PASS.
2. Intel x86_64 only; Apple Silicon and multi-OS are `NOT_TESTED`.
3. ad-hoc signed, not notarized, hardened runtime on; Gatekeeper first-launch
   path is `NOT_TESTED`.
4. No auto-update; `~/Applications` install only (not a system-level install).
5. Tray/Quit automation needs Accessibility permission, which is not granted;
   the client gate must be executed by a human with real mouse/keyboard.
6. Only the Diagnostics page was visually inspected by the implementer; the
   Scenario Loader and Platform pages are covered by unit tests and are part of
   the client gate.
7. Icons are generated, not committed, because the repository requires every
   file under `docs/` to be strict UTF-8 (`tests/test_doc_encoding.py`).
8. cargo needs the rsproxy source-replacement env vars (or a warm cache with
   `CARGO_NET_OFFLINE=true`); this is a host prerequisite, not a code property.

## 8. Conclusion

The Harness builds, installs and runs as a real ad-hoc signed macOS app with a
live daemon child, and its automated gates are green. Client-level AC-01..04
remain `NOT_TESTED` until an independent verifier executes
`client-scenario.yaml` on this OS; nothing in this package should be read as a
client PASS.
