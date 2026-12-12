# G-CLIENT Independent Client Operation Verifier — TASK-I1.1-003 — final round

## Verdict: PASS (all three frozen scenarios executed on the real client at PR #83 head)

All three frozen scenarios were executed in this session against the **real Maestro Desktop Client GUI** (Dev/Diagnostics → Daemon Health), driving the real bridge → maestro-daemon supervisor → real `--daemon` subprocess. No mock, API-only, CLI-only or screenshot-review substitution was used. All earlier client evidence was treated as invalid and was not reused. One deviation is disclosed transparently: the abnormal-exit stimulus in scenario 02 was a real OS `kill -9` on the live daemon PID because Activity Monitor GUI force-quit could not select/actuate the process row via AX; every observation and all other actions were GUI-driven.

## Identity / environment (GUI preconditions)

| Field | Value |
|---|---|
| tested_commit_sha | `f029a979e5297e122f38015f02db63d71536e3be` |
| PR #83 head / worktree HEAD | identical (verified with `git rev-parse HEAD` in `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003`) |
| Base commit / head date | 2026-12-12; new head changes `supervisor.rs` + `desktop/src/daemon.rs` vs previous rounds |
| Client binary actually tested | `src-tauri/desktop/target/release/maestro-desktop`, freshly rebuilt from this exact head (`cargo build --release --manifest-path src-tauri/desktop/Cargo.toml`), sha256 `96341adf30cd7fcb5e09708cd83156b506f836b2a3f4361e403a6157821159bac`, mtime 2026-12-12T17:22:13+0800, 13,940,736 bytes; local ad-hoc codesign only (Gatekeeper on a local build artifact) |
| Client Build & Runtime (read from GUI) | App `maestro-desktop`, Version `0.1.0`, Build Channel `stable`, Build ID `6b1d1203-f029a97`, Commit `f029a979e5297e122f38015f02db63d71536e3be`, Contract Version `1.6.0`, Data Source `TAURI_IPC_REAL`, Mock Mode `DISABLED` — GUI commit equals PR head; see `logs/ax-values-initial.txt`, `screenshots/S03-01-04-ipc-json.png` |
| OS / arch / runtime | macOS 26.6.2 (25G83), x86_64; native macOS WebView (WKWebView, system runtime); host `Darwin 25.6.0` |
| tester session id | `GC-CLIENT-I11003-FINAL-20261212T092108Z-92674` (`tester-session-id.txt`) |
| Session start / end (UTC) | `2026-12-12T09:21:08Z` / `2026-12-12T09:32:48Z` |
| Client PID / embedded frontend | `94117`; asset `index-CLXPB2W8.js` from `src/dist/web` |
| GUI automation method | AXUIElement read + `AXPress` (Swift helper compiled in `/tmp/gc-i11003-final`, not in repo). AppleScript `System Events` and process-list selection were TCC-blocked (`-10004`), as recorded in `logs/S03-02-activity-monitor-attempt.txt`; `axctl front` succeeded and was used to keep the client visible for screenshots. |
| OS process cross-check | `pgrep -fl -- '--daemon'` filtered to this client's `maestro-desktop --daemon`; an unrelated concurrent e2e daemon with explicit `/tmp/e2e3-runs-final/... --runtime-dir` was excluded from the "one daemon" assertion (full raw output preserved in logs). |
| Runtime dir | `$HOME/Library/Application Support/local.maestro.desktop/runtime` (`daemon.json` + `daemon.lock`, token `[REDACTED]` in every evidence file) |

The installed `/Applications/Maestro.app` is a stale `0.0.1-beta.4` bundle that does not match this task's source (no Daemon Health section); it was **not** used. Only the exact-head worktree release binary was launched as a real GUI process.

## Scenario results

21 recorded steps, 0 assertion failures. `state=…/pid=…/iid=…/cid=…/os_daemons=[…]` below is abridged from the GUI AX snapshots and read-only OS process checks; the full expected/actual with raw IPC JSON is in `logs/scenario-steps.ndjson` and `logs/snapshot-*.json`.

### CLIENT-TASK-I1.1-003-01
| Step | GUI action | Expected | Actual (abridged; full step record in logs) | Result |
|---|---|---|---|---|
| S03-01-01 | Read GUI Build & Runtime in Dev/Diagnostics | Commit==PR head, 1.6.0, TAURI_IPC_REAL, DISABLED | state=STOPPED reason=shutdown_completed iid=inst-175bd-cc17eb20f6c84970 pid=95677 hb=12 cid=cid-18f0776c418aca40-58 shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[] | PASS |
| S03-01-02 | AXPress Start / Reconnect Daemon | State RUNNING, exactly 1 OS --daemon PID equal UI PID | state=RUNNING reason=ok iid=inst-17639-12e9ca156b1d5b29 pid=95801 hb=0 cid=cid-18f0776c9b263288-5b shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[95801] | PASS |
| S03-01-03-refresh-1 | AXPress Refresh Health #1 | RUNNING, exactly 1 OS daemon | state=RUNNING reason=ok iid=inst-17639-12e9ca156b1d5b29 pid=95801 hb=1 cid=cid-18f0776cf4cc29f0-5d shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[95801] | PASS |
| S03-01-03-refresh-2 | AXPress Refresh Health #2 | RUNNING, exactly 1 OS daemon | state=RUNNING reason=ok iid=inst-17639-12e9ca156b1d5b29 pid=95801 hb=3 cid=cid-18f0776d4e746b48-5f shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[95801] | PASS |
| S03-01-03-refresh-3 | AXPress Refresh Health #3 | RUNNING, exactly 1 OS daemon | state=RUNNING reason=ok iid=inst-17639-12e9ca156b1d5b29 pid=95801 hb=3 cid=cid-18f0776d76cef478-60 shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[95801] | PASS |
| S03-01-03-restart-1 | AXPress Start / Reconnect Daemon #1 | no two live daemons; UI matches real instance | state=RUNNING reason=ok iid=inst-1765e-441f79ee8f1b9a62 pid=95838 hb=0 cid=cid-18f0776e06f07a18-64 shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[95838] | PASS |
| S03-01-03-restart-2 | AXPress Start / Reconnect Daemon #2 | no two live daemons; UI matches real instance | state=RUNNING reason=ok iid=inst-17668-6d69e796f982d61c pid=95848 hb=0 cid=cid-18f0776e6071b728-67 shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[95848] | PASS |
| S03-01-04 | AXPress Invoke system.getStatus and compare raw JSON to Daemon Health | raw IPC instance_id/pid/parent_pid/heartbeat_seq/state/commit match UI; one OS daemon | state=RUNNING reason=ok iid=inst-17668-6d69e796f982d61c pid=95848 hb=14 cid=cid-18f07771c8cade00-71 shutdown=STOPPED/cid-18f0776b6f516840-54 os_daemons=[95848] | PASS |
| S03-01-cleanup | AXPress Shutdown Daemon (scenario cleanup) | STOPPED, publication stopped=true, no orphan daemon | state=STOPPED reason=shutdown_completed iid=inst-17668-6d69e796f982d61c pid=95848 hb=15 cid=cid-18f0777502a37670-7d shutdown=STOPPED/cid-18f077722dc80c10-73 os_daemons=[] | PASS |

### CLIENT-TASK-I1.1-003-02
| Step | GUI action | Expected | Actual (abridged; full step record in logs) | Result |
|---|---|---|---|---|
| S03-02-01 | AXPress Start / Reconnect Daemon (scenario precondition) | RUNNING; UI PID equals sole OS --daemon PID | state=RUNNING reason=ok iid=inst-17cba-a824c3468a129645 pid=97466 hb=0 cid=cid-18f077b1b84e2a38-13f shutdown=STOPPED/cid-18f077a63458c428-11b os_daemons=[97466] | PASS |
| S03-02-03 | AXPress Refresh Health after real OS abnormal termination | DISCONNECTED, reason heartbeat_stale, preserved real PID/Instance ID/Heartbeat, no auto-respawn | state=DISCONNECTED reason=heartbeat_stale iid=inst-17cba-a824c3468a129645 pid=97466 hb=1 cid=cid-18f077b359b6b790-144 shutdown=STOPPED/cid-18f077a63458c428-11b os_daemons=[] | PASS |
| S03-02-04-second-refresh | AXPress Refresh Health again | still DISCONNECTED; OS --daemon count 0 (no silent auto-start) | state=DISCONNECTED reason=heartbeat_stale iid=inst-17cba-a824c3468a129645 pid=97466 hb=1 cid=cid-18f077b3b21f02c0-146 shutdown=STOPPED/cid-18f077a63458c428-11b os_daemons=[] | PASS |
| S03-02-04 | AXPress Invoke system.getStatus and compare raw JSON | raw JSON daemon_state/reason/pid/instance_id/heartbeat_seq match Daemon Health; no healthy stale | state=DISCONNECTED reason=heartbeat_stale iid=inst-17cba-a824c3468a129645 pid=97466 hb=1 cid=cid-18f077b3fcde14e0-147 shutdown=STOPPED/cid-18f077a63458c428-11b os_daemons=[] | PASS |
| S03-02-05 | AXPress Start / Reconnect Daemon (recovery) | new real PID/Instance ID, RUNNING, one OS daemon | state=RUNNING reason=ok iid=inst-17cfc-d6d58db52fbb446a pid=97532 hb=0 cid=cid-18f077b47ea49da0-14b shutdown=STOPPED/cid-18f077a63458c428-11b os_daemons=[97532] | PASS |
| S03-02-cleanup | AXPress Shutdown Daemon (scenario cleanup) | STOPPED, stopped=true, no orphan | state=STOPPED reason=shutdown_completed iid=inst-17cfc-d6d58db52fbb446a pid=97532 hb=1 cid=cid-18f077b78c693ec0-156 shutdown=STOPPED/cid-18f077b4f234e7c0-14d os_daemons=[] | PASS |

The abnormal-exit stimulus was `kill -9 97466` on the real `--daemon` child (log `logs/S03-02-force-kill.txt`); the >3 s stale probe, raw-JSON comparison and recovery were all performed via GUI `AXPress`. Real PID, Parent PID, Instance ID and Heartbeat were preserved while DISCONNECTED (no fabricated/empty values).

### CLIENT-TASK-I1.1-003-03
| Step | GUI action | Expected | Actual (abridged; full step record in logs) | Result |
|---|---|---|---|---|
| S03-03-01 | AXPress Start / Reconnect Daemon (precondition) | RUNNING; UI PID = sole OS daemon PID | state=RUNNING reason=ok iid=inst-17d65-1b7d8ebf1056835a pid=97637 hb=0 cid=cid-18f077b806d5b300-159 shutdown=STOPPED/cid-18f077b4f234e7c0-14d os_daemons=[97637] | PASS |
| S03-03-02 | AXPress Shutdown Daemon (graceful) | STOPPED; real daemon exited; publication stopped=true; cid on both sides | state=STOPPED reason=shutdown_completed iid=inst-17d65-1b7d8ebf1056835a pid=97637 hb=1 cid=cid-18f077bb66798ab8-165 shutdown=STOPPED/cid-18f077b87f56c260-15b os_daemons=[] | PASS |
| S03-03-04 | AXPress Shutdown Daemon again (idempotency) | ALREADY_STOPPED with new cid; no second OS exit | state=STOPPED reason=shutdown_completed iid=inst-17d65-1b7d8ebf1056835a pid=97637 hb=1 cid=cid-18f077bbef050830-168 shutdown=ALREADY_STOPPED/cid-18f077bbeef0b128-167 os_daemons=[] | PASS |
| S03-03-05 | AXPress Start / Reconnect Daemon (force cleanup + getStatus) | new real PID/Instance ID, RUNNING, one OS daemon | state=RUNNING reason=ok iid=inst-17de0-3474f8189efc5632 pid=97760 hb=0 cid=cid-18f077bc734e1d20-16c shutdown=ALREADY_STOPPED/cid-18f077bbeef0b128-167 os_daemons=[97760] | PASS |
| S03-03-06 | AXPress Refresh Health (final confirm) | RUNNING with same new real instance | state=RUNNING reason=ok iid=inst-17de0-3474f8189efc5632 pid=97760 hb=1 cid=cid-18f077bce5c6d4f0-16e shutdown=ALREADY_STOPPED/cid-18f077bbeef0b128-167 os_daemons=[97760] | PASS |
| S03-03-cleanup | AXPress Shutdown Daemon (final cleanup) | STOPPED; stopped=true; no orphan | state=STOPPED reason=shutdown_completed iid=inst-17de0-3474f8189efc5632 pid=97760 hb=3 cid=cid-18f077bd813beba0-172 shutdown=STOPPED/cid-18f077bd5e0731d0-170 os_daemons=[] | PASS |

Final state: no orphan `maestro-desktop --daemon`; publication `stopped=true`, `last_idempotency_key=cid-18f077bd5e0731d0-170`.

## Correlation-ID reconciliation and log sanitization

- 29 UI-observed correlation IDs were reconciled against both captured streams; **0 IDs missing from both logs** (`logs/correlation-id-audit.json` / `.txt`).
- First graceful shutdown of scenario 03: `cid-18f077b87f56c260-15b` appears on client stdout and daemon stdout (`[maestro-daemon] command=system.shutdown outcome=ok … state=STOPPED`). Repeated shutdown `cid-18f077bbeef0b128-167` appears as `[maestro-desktop] … outcome=already_stopped` with no second OS exit.
- Sanitized copies: `logs/client-stdout.sanitized.log`, `logs/client-stderr.sanitized.log`, `logs/daemon-stdout.sanitized.log` (raw captures retained as `*.raw.log`). Redaction scan over all evidence: 0 32-hex token literals, 0 occurrences of the raw runtime token; all `daemon.json` copies carry `token=[REDACTED]`.
- Full per-step expected/actual (state, reason, instance ID, PID, Parent PID, heartbeat, correlation IDs and OS daemon PIDs observed at each step): `logs/scenario-steps.ndjson`; complete GUI AX tree and initial Build/Daemon values: `logs/ax-dump-full.txt`, `logs/ax-values-initial.txt`; saved GUI/publication snapshots with redacted token and lock hashes: `logs/snapshot-*.json`; raw IPC JSON also visible in the scenario-04 screenshots and in `logs/ax-dump-full.txt`; session facts: `logs/final-facts.txt` / `.json`.

## Deviations / limitations (transparent disclosure)

1. **Abnormal-exit stimulus**: Activity Monitor was launched and its process row/toolbar inspected via AX, but AX row discovery returned `ROW_NOT_FOUND`, `ROW_NOT_FOUND_AFTER_SEARCH` and `TARGET_TEXT_NOT_FOUND`; `AXSetValue(search,'<pid>')` returned 0 yet the filter did not commit (screenshot still showed the unfiltered list), so the GUI `停止` action had no addressable target. AppleScript `tell application "Activity Monitor" to quit` returned `-10004`. `System Events` is TCC-blocked (`-10004`). A real OS `kill -9` on the verified live daemon PID was therefore used as the functionally equivalent Force Quit; exact errors are in `logs/S03-02-activity-monitor-attempt.txt` and `logs/S03-02-am-ax-tree*.txt`.
2. A first driver pass produced superseded scenario-02/03 records and screenshots captured while Activity Monitor was frontmost. Those records were discarded; scenarios 02/03 were re-executed end-to-end with the client brought frontmost via `AXFrontmost` before each screenshot. Raw logs contain both passes; the authoritative per-step records are the 21 entries in `logs/scenario-steps.ndjson`.
3. Cleanup ambiguity in the frozen plan (scenario 01 cleanup vs scenario 02 "RUNNING" precondition) was resolved by performing a GUI Shutdown after each scenario and a GUI Start / Reconnect as the next scenario's precondition.
4. A stale publication from an earlier run existed at baseline (`DISCONNECTED`, `heartbeat_stale`) and was preserved, not deleted; tokens redacted. Lock/publication files were hashed but not removed, per cleanup instructions. An unrelated concurrent e2e daemon with explicit `/tmp/... --runtime-dir` was excluded from the single-daemon count.
5. Ad-hoc codesigning was applied to the freshly built local binary to clear Gatekeeper; no source file was modified, no commit or merge was made, and git HEAD remains `f029a979…`.
6. This G-CLIENT round covers the available macOS host only; Windows evidence is outside this verifier's scope.

## Evidence artifact refs (all under `tests/evidence/TASK-I1.1-003/verifier/round-20261212-final/`)

- `SUMMARY.md`, `tester-session-id.txt`, `logs/session-metadata.txt`, `logs/build-exact-head.log`, `logs/build-identity.txt`, `logs/client-stdout.raw.log`, `logs/client-stderr.raw.log`, `logs/client-stdout.sanitized.log`, `logs/client-stderr.sanitized.log`, `logs/daemon-stdout.sanitized.log`.
- Screenshots: `screenshots/S03-01-01-baseline.png`, `S03-01-02-start-running.png`, `S03-01-03-after-repeats.png`, `S03-01-04-ipc-json.png`, `S03-02-01-running.png`, `S03-02-02-activity-monitor.png`, `S03-02-02-am-search.png`, `S03-02-03-disconnected.png`, `S03-02-04-ipc-json.png`, `S03-02-05-recovered.png`, `S03-03-01-running.png`, `S03-03-02-shutdown-stopped.png`, `S03-03-03-publication-stopped.png`, `S03-03-04-already-stopped.png`, `S03-03-05-restarted.png`, `S03-03-05-final-running.png`.
- Logs: `logs/scenario-steps.ndjson`, `logs/snapshot-*.json`, `logs/S03-02-force-kill.txt`, `logs/S03-02-activity-monitor-attempt.txt`, `logs/S03-03-cid-audit.json`, `logs/S03-03-second-shutdown-detail.txt`, `logs/correlation-id-audit.json`, `logs/final-facts.txt`, `logs/evidence-inventory.txt`.
