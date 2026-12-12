# TASK-I1.1-017 — G-CLIENT independent client-operation verification (round 20261212T043038Z)

- PR 79 · branch `feature/TASK-I1.1-017/claim-i1.1-017-e7a63580-d3ea-42b5-86e5-70b337112eae`
- **tested_commit_sha = `318ef595857ea5f9ffab4cb72688716aa271a97c`** (`git rev-parse HEAD` in the worktree; == PR head)
- base = `854b72d69c534ba2e8b56b1772b7dbe16ea9b97b` (`git merge-base 318ef595 origin/main`)
- Client built with MSVC (`stable-x86_64-pc-windows-msvc`), installed per-user, operated with real mouse/keyboard; every value read back from the real rendered UI, the OS process table and `runtime/daemon.json`.
- Operator: independent client operation verifier (not an author). No commit, no push.

## Verdict table

| Scenario | AC | Verdict |
|---|---|---|
| CLIENT-TASK-I1.1-017-01 — Daemon Health via real bridge (Refresh Health / Start-Reconnect) | AC-01 | **PASS** |
| CLIENT-TASK-I1.1-017-02 — Shutdown Daemon, repeat shutdown, restore | AC-02 | **PASS** |
| CLIENT-TASK-I1.1-017-03 — Contract 1.6.0 SystemStatus in UI and raw reply | AC-03 | **PASS** |

## Build / install identity

| Item | Value |
|---|---|
| installer | `Maestro Desktop Client_0.1.0_x64_en-US.msi`, 4 636 672 B, **sha256 `4a4ba0708325abe9962e6ac14faa71f0022f2e79d03313644391e0ff3c03ee15`** |
| built exe | sha256 `f6f810eeba4d7b1680c1450adf560e895ff1c7c721b82adbb83bebb6c2b1e37d` |
| installed exe | `%LOCALAPPDATA%\Programs\Maestro Desktop Client\maestro-desktop.exe`, **sha256 `e71ae9ab10865a44ebdb2f73fa731677282e346c6ebe822a1f1a3596bacffcfb`** (differs from the built exe: expected Tauri bundling patch) |
| UI self-report | Commit `318ef595857ea5f9ffab4cb72688716aa271a97c`, Contract Version `1.6.0`, Version Contract `1.6.0`, Data Source `TAURI_IPC_REAL`, Mock Mode `DISABLED`, Build ID `6b1cce9f-318ef59` |
| host | Windows 11 10.0.26200 x64, WebView2 `158.0.4370.61`, window class `Tauri Window`, 349 UIA nodes / 143 text nodes, real `--type=renderer` child |

## Headline evidence

1. **Real daemon, real process table.** `Start / Reconnect Daemon` spawned `maestro-desktop.exe --daemon --runtime-dir …\local.maestro.desktop\runtime` **PID 24088, parent 31516** (the client). UI showed the same PID/instance `inst-5e18-884a1d29c85b0201`; `runtime/daemon.json` carried `pid=24088`, `instance_id=inst-5e18-884a1d29c85b0201`, `stopped=false`. CIM: `process/cim-s01-after-reconnect.json`.
2. **Refresh Health** produced a real `system.getStatus` round trip: a new cid was painted 0.87 s after the click (`cid-18f0689ceef77d74-19`), the block settled on `cid-18f0689d486bcf18-1a`, and both appear once in the client log.
3. **Graceful shutdown.** `Shutdown Daemon` → result `STOPPED`, message `daemon stopped by system.shutdown`, cid `cid-18f0690c651758c0-170`; daemon PID 3804 **really exited**; publication `stopped=true`; log shows exactly one daemon line and one desktop line under that cid.
4. **Repeat shutdown.** `ALREADY_STOPPED`, message `daemon is not running (shutdown_completed)`, **new** cid `cid-18f0690e1d49c404-177`; no second exit path, no new or killed process (only the client remained).
5. **Restore** produced a new real daemon: PID 30120, `inst-75a8-d4bc4e46237167`.
6. **Contract 1.6.0.** Build & Runtime shows `Contract Version 1.6.0` / `Version Contract 1.6.0`; the raw `system.getStatus` reply contains all nine formal fields with correct types (`instance_id` str, `pid`/`parent_pid`/`heartbeat_seq`/`uptime_ms` int, `heartbeat_at`/`started_at`/`reason`/`scan_state` str) **and** the six pre-existing fields (`daemon_state`, `db_state`, `active_runs`, `scan_state`, `correlation_id`, `build`); the Daemon Health block matches the raw JSON on all 11 displayed fields.
7. **Auxiliary schema audit** (labelled `auxiliary_only`): head title `Maestro IPC Contract 1.6.0`; `$defs/SystemStatus` = the four 1.5.0 keys + eight new health fields; base→head **removed=[]**, **retyped={}**, `scan_state` stays `string`.

## Correlation-id reconciliation totals

`logs/final-audit-summary.json`, `logs/log-audit-0{1,2,3}.json`. Log: 1 421 lines, 518 distinct cids, 518 `[maestro-desktop]` cid lines, 896 `[maestro-daemon]` cid lines.

| Scenario | UI cids | exactly one desktop line each | daemon lines match expectation |
|---|---|---|---|
| 017-01 | 4 | 4/4 | 4/4 |
| 017-02 | 5 | 5/5 | 5/5 |
| 017-03 | 1 | 1/1 | 1/1 |

Daemon-side expectation model (from the code, confirmed by the log): a `system.getStatus` cid reaches the daemon **twice** — `probe_instance` then `status` both use the bridge cid — so 2 daemon lines when a daemon is alive and **0** when the publication is already `STOPPED`; a `system.shutdown` cid that a live daemon accepted has 1 daemon line; `ALREADY_STOPPED` has none (no process left).

## Residual limitations / deviations (none of them a functional failure)

1. **Audit-line duplication for getStatus.** Step 7 of the frozen plan says "one daemon-side line per cid"; the implementation writes **two** `[maestro-daemon] command=system.getStatus outcome=ok … correlation_id=<cid>` lines per UI getStatus cid (supervisor probe + status). All values and outcomes agree; this is log duplication, not a functional mismatch. Flagged for the gate owner.
2. **Continuous polling.** The Diagnostics screen polls `system.getStatus` every 1 500 ms, so the health block repaints constantly. The cid painted right after a click and the cid it settles on are both recorded (scenario 01 step 3); no poll cid is counted as a UI action.
3. **Port 9222 contamination on this host.** Two unrelated `msedgewebview2.exe` (PIDs 9768, 25752) listen on 127.0.0.1:9222; the first launch therefore exposed no debug port and was closed unused. All evidence comes from a relaunch on `--remote-debugging-port=9339`.
4. **Scenario 02 executed three times** to fix screenshot framing after scroll position moved the rows out of view; `scenarios/s02.json` and the S02 screenshots are the final cycle (05:02Z). Earlier cycles' cids remain in the log but are not part of the reconciliation set. `S02-01` still shows the `Shutdown Result` rows left over from the previous cycle (same session, real UI state, recorded verbatim).
5. **Installer invocation.** The MSI is installed through a `.cmd` wrapper (`scripts/install.cmd`) because direct `msiexec` invocations from the tool sandbox hung before creating a log; exit code 0 and the verbose MSI log are captured.
6. **Daemon restart semantics (D-1).** After a graceful close the publication is `stopped:true`; a relaunched client needs the in-app `Start / Reconnect Daemon`. Used deliberately; automatic daemon start is out of scope and was not judged.
7. **DB state is `NOT_INITIALIZED`.** Per the round instruction the pre-run DB artefacts were archived and moved aside, so the fresh profile recreates an empty DB. DB diagnostics belong to TASK-I1.1-016, not this card.
8. **macOS**: no host available; Windows x64 + WebView2 is the tested platform scope.

## Cleanup record

- Client closed through the real window close button (hardware click at (1478, 223), `2026-12-12T05:06:07Z`): client PID 31516 and daemon PID 30120 both gone; `runtime/daemon.json` ends `stopped=true`, `heartbeat_seq=201`, `heartbeat_at=2026-12-12T05:06:07Z`, token `[REDACTED]`; daemon log line `event=parent_exit reason=stdin_eof outcome=ok`. `process/close-timeline.json`.
- No Maestro process was killed outside this session; no stale client/daemon existed before the install (`tasklist` check at 04:31Z).
- The client was **not** uninstalled and the profile was **not** deleted. Pre-run DB artefacts are preserved under `archive/profile-pre/` with hashes in `archive/profile-manifest.json`; `archive/profile-move-log.json` lists exactly the four moved DB artefacts (`maestro.db`, `migrations`, `backups`, `diagnostics`).
- Sanitized stdout: `logs/client-stdout.sanitized.log`, 1 421 lines, 0 secret-word hits, 0 hex-token redactions (`logs/sanitize-report.json`).

## Files

```
run-metadata.json, SUMMARY.md
SCENARIO-CLIENT-TASK-I1.1-017-01.md, -02.md, -03.md
scenarios/s01.json, s02.json, s03.json
screenshots/S01-01..04, S02-01..05, S03-01..02 (.png)
logs/client-stdout.log, client-stdout.sanitized.log, log-audit-01..03.json,
     final-audit-summary.json, schema-audit-03.json, sanitize-report.json,
     tauri-build.log, msi-install-verbose.log, build-hashes.txt
uia/ (raw UIA dumps + cdp-*.json renderer captures), process/ (CIM snapshot, close timeline)
archive/profile-manifest.json, profile-move-log.json, profile-pre/
scripts/ (round harness: s17.py, cdpfast.py, run01-03.py, reconcile.py, sanitize.py, audit_schema03.py, launch/forward/install .cmd)
```
