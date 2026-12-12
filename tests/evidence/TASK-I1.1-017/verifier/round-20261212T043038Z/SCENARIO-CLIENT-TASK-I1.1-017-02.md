# CLIENT-TASK-I1.1-017-02 — Shutdown Daemon via the real bridge (AC-02)

- Task: TASK-I1.1-017 · Gate: G-CLIENT (DOC-044 V1.9.2)
- Same installed build/session as scenario 01 (`318ef595…`, MSI `4a4ba070…3ee15`, client PID 31516)
- Action channel: Win32 hardware mouse on the real Tauri window; read-back from the renderer DOM (CDP), the OS process table (`tasklist` + `CreateToolhelp32Snapshot`) and `runtime/daemon.json`
- Verdict: **PASS**

## Frozen steps → real action → expected vs actual

| # | Frozen step | Real action performed (input channel) | Expected (plan verbatim) | Actual (verbatim) |
|---|---|---|---|---|
| 1 | 在 Daemon Health 区块记录 State=RUNNING 与 PID；截图 S02-01 | Real wheel scroll (`focus_section`) then hardware click-free read-back; shot | State=RUNNING + PID recorded | State `RUNNING`, Instance ID `inst-edc-78e02daa241ca73`, PID `3804`, Parent PID `31516`, Reason `ok`, Heartbeat Seq `60`, Heartbeat At `2026-12-12T05:02:30Z`, Started At `2026-12-12T05:01:28Z`, Uptime (ms) `61145`. Pre-click Shutdown rows (recorded as required): `ALREADY_STOPPED` / `daemon is not running (shutdown_completed)` / `cid-18f068fcadffd7d4-13f` — stale values left by the previous shutdown cycle, carried in the same client session. Shot `screenshots/S02-01.png`. |
| 2 | 用鼠标点击 danger 按钮 Shutdown Daemon；等待真实 system.shutdown 往返，逐字记录 Shutdown Result / Message / Correlation ID；截图 S02-02 | Hardware click `Shutdown Daemon` (danger, red) at (887, 852) | Real reply from bridge → supervisor → daemon | Shutdown Result `STOPPED`; Shutdown Message `daemon stopped by system.shutdown`; Shutdown Correlation ID `cid-18f0690c651758c0-170`. Health after: `■ STOPPED (stopped) — reason: shutdown_completed`. Shot `screenshots/S02-02.png`. |
| 3 | 用 tasklist/CIM 确认 daemon 进程退出；读取 runtime publication 状态为 STOPPED（reason=shutdown_completed）；截图 S02-03 | Process table poll + publication read | daemon PID gone, publication stopped | PID `3804` gone from the process table (`daemon_exited=true`; only `31516 maestro-desktop.exe` remains). Publication: `stopped=true`, `pid=3804`, `instance_id=inst-edc-78e02daa241ca73`; UI reason on the same status reply is `shutdown_completed`. Shot `screenshots/S02-03.png`. |
| 4 | 核对 client-stdout.log 从 L 起有一行 `[maestro-desktop] command=system.shutdown outcome=ok correlation_id=<cid> daemon_state=STOPPED`，daemon stdout 有同 cid 且 outcome=ok 的一行；写入 logs/log-audit-02.json | Log audit from offset L | one desktop line + one daemon line, same cid | `[maestro-daemon] command=system.shutdown outcome=ok correlation_id=cid-18f0690c651758c0-170 instance_id=inst-edc-78e02daa241ca73 state=STOPPED` **and** `[maestro-desktop] command=system.shutdown outcome=ok correlation_id=cid-18f0690c651758c0-170 daemon_state=STOPPED`. Exactly one line on each side. `logs/log-audit-02.json`. |
| 5 | 再次点击 Shutdown Daemon；期望 Shutdown Result=ALREADY_STOPPED、出现新 cid、无第二次退出信号且无新的 daemon 被误杀；截图 S02-04 | Hardware click `Shutdown Daemon` again at (887, 859) | ALREADY_STOPPED, new cid, no second OS exit | Result `ALREADY_STOPPED`; Message `daemon is not running (shutdown_completed)`; Correlation ID `cid-18f0690e1d49c404-177` (≠ `…-170` → new cid). Only a `[maestro-desktop] … outcome=already_stopped …` line appears; **no** daemon line, because there is no daemon process left to log. Process table after: only `31516 maestro-desktop.exe` (no new/spawned daemon, nothing killed). Shot `screenshots/S02-04.png`. |
| 6 | 点击 Start / Reconnect Daemon 恢复运行，记录新 PID/Instance ID 与 cid，供场景 03 使用；截图 S02-05 | Hardware click `Start / Reconnect Daemon` at (707, 859) | New real PID/instance | State `RUNNING`, Instance ID `inst-75a8-d4bc4e46237167`, PID `30120`, Parent PID `31516`, Reason `ok`, Correlation ID `cid-18f0690f2332e624-17d`; log shows the real `[maestro-daemon] event=started … pid=30120`. Shot `screenshots/S02-05.png`. |

## Judgement against `expected_result`

First `Shutdown Daemon` went bridge → `maestro-daemon` supervisor → real `system.shutdown`; the result/message/cid come from the real reply; the daemon process really exited and the publication is `STOPPED`; both sides carry exactly one line under the same cid and no token/secret appears. The repeat click returned `ALREADY_STOPPED` with a **new** cid and produced no second exit path and no process change. The restore produced a new real PID/instance. **PASS.**

## Evidence refs
`screenshots/S02-01.png` … `S02-05.png`; `scenarios/s02.json`; `logs/log-audit-02.json`; `logs/client-stdout.sanitized.log`; `process/close-timeline.json`.
