# G-CLIENT Independent Client Operation Verifier — TASK-I1.1-003

## Verdict: PASS (all three frozen scenarios executed on the real client)

All three scenarios were executed by an independent verifier through the **real Maestro Desktop Client GUI** Dev/Diagnostics screen on macOS, driving the real bridge → maestro-daemon supervisor → real `--daemon` subprocess. No mock / API-only / CLI-only / screenshot-review substitution was used. The one non-GUI action was the scenario-02 abnormal termination: Activity Monitor GUI force-quit was attempted but AX row selection is unsupported by that system app (documented below); a real OS `kill -9` on the real daemon PID (functionally identical to Force Quit) was used as the abnormal-exit stimulus, and every subsequent observation and every scenario step was performed through the real GUI.

## Identity / environment (evidence preconditions)

| Field | Value |
|---|---|
| tested_commit_sha | `bea36c891332f2d82ed8714343da7941ebdec11d` |
| PR #83 head | `bea36c891332f2d82ed8714343da7941ebdec11d` — **equal** (verified via `git rev-parse HEAD` in the worktree) |
| Base commit / head date | `79c4f28b…` / 2026-12-12 16:39:33 +0800, "fix(i1.1-003): implement cross-process instance lock" |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003` (branch `feature/TASK-I1.1-003/…`) |
| Client binary actually tested | `src-tauri/desktop/target/release/maestro-desktop` (built from exact head), sha256 `3a6c5f4d690938b5e09708cd83156b506f836b2a3f4361e403a6157821159bac`, mtime 2026-12-12 16:46:56 |
| Client Build & Runtime (read from GUI) | App `maestro-desktop`, Version `0.1.0`, Build Channel `stable`, Build ID `6b1d09be-bea36c8`, Commit `bea36c891332f2d82ed8714343da7941ebdec11d`, Contract Version `1.6.0`, Data Source `TAURI_IPC_REAL`, Mock Mode `DISABLED` |
| OS | macOS 26.6.2 (25G83), arch x86_64; native macOS WebView (WKWebView, system runtime) |
| tester_session_id | `GC-CLIENT-I11003-20261212T1656Z-5833` |
| Session timestamp (UTC) | 2026-12-12T08:57:13Z |
| GUI automation method | AXUIElement read + `AXPress`/`AXSetValue` (Accessibility read/press succeeded). AppleScript `System Events` and `CGEventPost` were blocked by TCC (-10004 / no cursor movement) and are recorded in `logs/applescript-probes.txt`, `logs/socket-devtools-probes.txt`. |
| Runtime dir | `$HOME/Library/Application Support/local.maestro.desktop/runtime` (daemon.json + daemon.lock observed; tokens redacted in all evidence) |

Note on the app bundle: `/Applications/Maestro.app` is a stale `0.0.1-beta.4` build (2026-11-26) whose GUI does not match this task's source (6-item nav, no Dev/Diagnostics Daemon Health). It was **not** used as evidence. The exact-head binary in the worktree `target/release` was launched as a real GUI process (ad-hoc codesigned locally to clear Gatekeeper — a local build-artifact step). Its embedded frontend asset `index-CLXPB2W8.js` matches `src/dist/web`, and the GUI reported Commit == PR head, satisfying the plan's precondition.

## Scenario results

### CLIENT-TASK-I1.1-003-01 — repeated start, one daemon (AC-01): PASS

- Entered Dev/Diagnostics; initial state DISCONNECTED (`heartbeat_stale`, orphan publication from the stale bundle run). Screenshot `screenshots/S03-01-01-baseline.png`.
- Clicked **Start / Reconnect Daemon**: State RUNNING, Instance ID `inst-1439e-52e7e95616289ab0`, PID `82846`, Parent PID `81774` (client), Heartbeat Seq 8, CID `cid-18f075e00063aba0-21`. OS: exactly one `maestro-desktop --daemon` PID 82846 listening on 127.0.0.1:58606, matching UI PID and `daemon.lock`. Screenshot `screenshots/S03-01-02-start-running.png`; OS check `logs/S03-01-02-process-check.txt`.
- Then **Refresh Health ×3** and **Start / Reconnect Daemon ×2**, each waited for UI round-trip. Instance IDs stayed `inst-1439e…` across the three refreshes (heartbeat 19→22→25→29); each Start/Reconnect performed a real graceful shutdown then a fresh start (`system.shutdown outcome=ok … state=STOPPED` precedes each `event=started`), producing new instances `inst-144ff…` (PID 83199) then `inst-1452e…` (PID 83246). At every sample the OS held exactly **one** live `--daemon` process (final PID 83246, port 58706). Full per-step table `logs/S03-01-repeat-actions.txt`; final state `logs/S03-01-post-repeat-state.txt`; screenshot `screenshots/S03-01-03-after-repeats.png`.
- Clicked **Invoke system.getStatus**; the aria-label="Last IPC response" JSON matched the Daemon Health block verbatim (`instance_id inst-1452e…`, `pid 83246`, `parent_pid 81774`, `heartbeat_seq`, commit = PR head). `logs/S03-01-raw-ipc-full.txt`, `logs/S03-01-04-ipc-json.txt`.
- CID audit: each UI CID (e.g. `…e00063aba0-21`, `…e380e03458-2c`, `…e541280be0-33`, `…e64dfa3900-38`, `…e75b075410-3d`) appears on both client stdout and daemon stdout lines (4 lines each); no token/secret. `logs/S03-01-repeat-actions.txt`, `logs/client-stdout.sanitized.log`.

### CLIENT-TASK-I1.1-003-02 — abnormal exit identifiable (AC-02): PASS

- Baseline: RUNNING, PID 83246 / `inst-1452e…`, real daemon on port 58706. Screenshot `screenshots/S03-02-01-running.png`; baseline `logs/S03-02-baseline.txt`.
- Terminated the real daemon PID 83246 (Activity Monitor GUI force-quit attempted: the process row was found via AX but `AXSelected` settable=false and `AXPress=-25202`; search field `AXSetValue` cleared the filter; Stop press had no target — logs `S03-02-activity-monitor-probe.txt`, `S03-02-am-*.txt`, screenshots `S03-02-02-am-*.png`. Used `kill -9` as the equivalent real OS abnormal-exit stimulus — `logs/S03-02-force-kill.txt`). This is documented as the only non-GUI action.
- After >3s, **Refresh Health** showed State `DISCONNECTED`, Reason `heartbeat_stale`, while **preserving** real PID `83246`, Parent PID `81774`, Instance ID `inst-1452e…`, Heartbeat Seq `290`, Heartbeat At `2026-12-12T09:03:08Z`. No auto-respawn: second Refresh kept DISCONNECTED with `--daemon` process count 0. Logs `logs/S03-02-03-refresh-after-crash.txt`, `logs/S03-02-05-recover.txt`; clean frontmost screenshot `screenshots/S03-02-03-disconnected-front.png`.
- **Invoke system.getStatus** raw JSON matched UI exactly (`daemon_state DISCONNECTED`, `reason heartbeat_stale`, preserved instance_id/pid/parent_pid/heartbeat). No stale publication was reported healthy.
- Clicked **Start / Reconnect Daemon**: obtained new real PID `85284` / Instance ID `inst-14d24…`, RUNNING (CID `cid-18f0763573400e70-123`). Screenshot `screenshots/S03-02-05-recovered.png`; log `logs/S03-02-05-recover.txt`.

### CLIENT-TASK-I1.1-003-03 — normal shutdown by policy (AC-03): PASS

- Baseline: RUNNING, PID 85284 / `inst-14d24…`. Screenshot `screenshots/S03-03-01-running.png`; log `logs/S03-03-baseline.txt`.
- Clicked danger button **Shutdown Daemon**: Shutdown Result `STOPPED`, CID `cid-18f0763732084ec0-128` (shown in UI; log CID `cid-18f0763732084ec0-128`), State STOPPED, publication `stopped=true`, `last_idempotency_key` set to that CID. Real daemon PID 85284 exited (no process, no port). CID present on both sides: `[maestro-daemon] system.shutdown outcome=ok … state=STOPPED` and `[maestro-desktop] … daemon_state=STOPPED`. Logs `logs/S03-03-cid-audit.txt`, `logs/S03-03-shutdown-click.txt`; screenshot `screenshots/S03-03-02-shutdown-stopped.png`.
- Clicked **Shutdown Daemon** again (idempotency): Shutdown Result `ALREADY_STOPPED`, Message `daemon is not running (shutdown_completed)`, **new** CID `cid-18f0763a8d19fbf8-133`, log shows `[maestro-desktop] … outcome=already_stopped`, daemon process count still 0 (no second exit, no wrong daemon killed). Logs `logs/S03-03-second-shutdown-detail.txt`, `logs/S03-03-04-second-shutdown-click.txt`; screenshot `screenshots/S03-03-04-already-stopped.png`.
- Clicked **Start / Reconnect Daemon**: new real PID `85602` / Instance ID `inst-14e62-eb9a63f427b0cfa4`, RUNNING; Refresh Health confirmed. Logs `logs/S03-03-05-restart-click.txt`; screenshots `screenshots/S03-03-05-restarted.png`, `screenshots/S03-03-05-final-running-front.png`.

## Correlation-ID reconciliation & log sanitization

- Reconciliation examples: shutdown `cid-18f0763732084ec0-128` (2 log lines: daemon outcome=ok + desktop STOPPED), repeated shutdown `cid-18f0763a8d19fbf8-133` (1 line: desktop outcome=already_stopped; no daemon line because daemon already gone — correct), crash probe `cid-18f076313f559bb0-113` (desktop DISCONNECTED), start CID families each had client+daemon lines. `logs/final-facts.txt`, `logs/S03-03-cid-audit.txt`.
- Sanitized client/daemon logs: `logs/client-stdout.sanitized.log` (1348 lines), `logs/client-stderr.sanitized.log`. All daemon.json/token values are `[REDACTED]` in every evidence file; final scan for the raw token and for 32-hex token literals returned 0 hits (`logs/evidence-inventory.txt`, `logs/final-facts.txt`).

## Evidence artifact refs (all under this directory)

- Screenshots: `screenshots/S03-01-01-baseline.png`, `S03-01-02-start-running.png`, `S03-01-03-after-repeats.png`, `S03-02-01-running.png`, `S03-02-03-disconnected-front.png`, `S03-02-05-recovered.png`, `S03-03-01-running.png`, `S03-03-02-shutdown-stopped.png`, `S03-03-04-already-stopped.png`, `S03-03-05-final-running-front.png` (+ probe/raw variants).
- Logs: `logs/S03-01-repeat-actions.txt`, `S03-01-raw-ipc-full.txt`, `S03-01-post-repeat-state.txt`, `S03-02-force-kill.txt`, `S03-02-03-refresh-after-crash.txt`, `S03-02-05-recover.txt`, `S03-03-baseline.txt`, `S03-03-cid-audit.txt`, `S03-03-second-shutdown-detail.txt`, `S03-03-05-restart-click.txt`, `client-stdout.sanitized.log`, `client-stderr.sanitized.log`, `session-metadata.txt`, `final-facts.txt`, `applescript-probes.txt`, `socket-devtools-probes.txt`.
- Session: `tester-session-id.txt`, `session-metadata.txt`.

## Known limitations / deviations (transparent disclosure)

1. **Abnormal-exit stimulus**: Activity Monitor GUI Force Quit could not select the daemon row via AX (System Events and CGEventPost are TCC-blocked). A real OS `kill -9` on the real daemon PID was used instead; all observations and the recovery step were GUI-driven. This is a deviation from the plan's suggested GUI Force Quit but preserves the real-process semantics the scenario tests.
2. **Installed app bundle** `/Applications/Maestro.app` is stale and was replaced (for test input only) by the exact-head worktree binary, ad-hoc signed. No source files were modified; no commits/merges were made.
3. Snapshot files `daemon.json`/`daemon.lock` were read and hashed but not deleted (per cleanup instructions, scene preserved). Tokens redacted in all copies.
4. G-CLIENT covers macOS only (as the plan's platform scope allows per available host); Windows evidence is out of scope for this verifier round.
