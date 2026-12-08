# SCENARIO-03 · CLIENT-TASK-I1.1-015-03 · AC-03 — shutdown result + correlation id reconciliation, and idempotent repeat

**Verdict: PASS**

Round: `round-20261208T140420Z`
Daemon under test: instance `inst-1fac-c7a5849b94a66651`, PID `8108`, parent `12124`, State `RUNNING` / `ok`.

## 1. First `Shutdown Daemon` (`uia/ac03-01-shutdown.json`)

Pre-click: `State RUNNING`, `Reason ok`, `PID 8108`, `Heartbeat Seq 28`, Shutdown fields `—`.
Click: real mouse at `[861,696]` on `Shutdown Daemon` (`rect [786,680]-[937,713]`).

| Elapsed from click | State | Reason | Heartbeat Seq | Shutdown Result | Shutdown Message | Shutdown Correlation ID |
| --- | --- | --- | --- | --- | --- | --- |
| 1643 ms | **STOPPED** | **shutdown_completed** | 29 | `STOPPED` | `daemon stopped by system.shutdown` | `cid-18ef4cfe4fca4174-9a` |
| 2937 ms | STOPPED | shutdown_completed | 29 | `STOPPED` | `daemon stopped by system.shutdown` | `cid-18ef4cfe4fca4174-9a` |

- Flip to `STOPPED` / `shutdown_completed` at **≈212 ms** after the click (≤ 5000 ms) ✔
- Visible `Shutdown Correlation ID` = `cid-18ef4cfe4fca4174-9a` ✔

Screenshots: `screenshots/ac03-01-pre-shutdown.png` (RUNNING), `screenshots/ac03-02-stopped.png`
(STOPPED block reads `■ STOPPED (stopped) — reason: shutdown_completed`, `Shutdown Result STOPPED`, `Shutdown Correlation ID cid-18ef4cfe4fca4174-9a`, `Uptime (ms) —`).

## 2. Log reconciliation of that exact cid (`logs/log-audit-ac03.json`)

`grep`-equivalent audit over the captured stdout found the cid verbatim exactly twice:

- L261 `[maestro-daemon] command=system.shutdown outcome=ok correlation_id=cid-18ef4cfe4fca4174-9a instance_id=inst-1fac-c7a5849b94a66651 state=STOPPED`
- L262 `[maestro-desktop] command=system.shutdown outcome=ok correlation_id=cid-18ef4cfe4fca4174-9a daemon_state=STOPPED`

Three-way match — UI value = `[maestro-desktop]` line = `[maestro-daemon]` line ✔
Total `command=system.shutdown` + `outcome=ok` lines in the whole capture: **2** (exactly one desktop/daemon pair).

## 3. Process gone (`logs/ac03-02-pid-gone.txt`)

- `tasklist /FI "PID eq 8108"` → `信息: 没有运行的任务匹配指定标准。` ✔
- `tasklist /FI "IMAGENAME eq maestro-desktop.exe"` → only `12124` (the shell), **no `--daemon` child** ✔

## 4. Second `Shutdown Daemon` — idempotency (`uia/ac03-03-second-shutdown.json`)

| Sample | State | Reason | Shutdown Result | Shutdown Message | Shutdown Correlation ID |
| --- | --- | --- | --- | --- | --- |
| pre (2nd click) | STOPPED | shutdown_completed | `STOPPED` | `daemon stopped by system.shutdown` | `cid-18ef4cfe4fca4174-9a` |
| +1.5 s | STOPPED | shutdown_completed | **`ALREADY_STOPPED`** | `daemon is not running (shutdown_completed)` | `cid-18ef4d049017a0e0-ae` |
| +3.5 s | STOPPED | shutdown_completed | `ALREADY_STOPPED` | `daemon is not running (shutdown_completed)` | `cid-18ef4d049017a0e0-ae` |

- `ALREADY_STOPPED` returned ✔ (equivalent terminal state accepted)
- Second cid has **no** `outcome=ok` line: the only line carrying `cid-18ef4d049017a0e0-ae` is
  L282 `[maestro-desktop] command=system.shutdown outcome=already_stopped correlation_id=cid-18ef4d049017a0e0-ae daemon_state=ALREADY_STOPPED`, and there is **no** `[maestro-daemon]` shutdown line for it (daemon already gone) → `shutdown_ok_count` stays **2** ✔
- `tasklist /FI "PID eq 8108"` after the second click → none ✔ (`logs/ac03-03-pid-gone.txt`)
- Screenshot: `screenshots/ac03-03-already-stopped.png`.

Sanitized log for this scenario: `logs/client-stdout.sanitized.log`; audit JSON: `logs/log-audit-ac03-final.json`
(`redaction_count = 0`, `shutdown_ok_count = 2`, `cid_hits = {cid-18ef4cfe4fca4174-9a: 2, cid-18ef4d049017a0e0-ae: 1}`).
