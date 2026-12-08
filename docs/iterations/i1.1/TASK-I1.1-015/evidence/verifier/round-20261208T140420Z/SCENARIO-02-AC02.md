# SCENARIO-02 · CLIENT-TASK-I1.1-015-02 · AC-02 — daemon death flips to DISCONNECTED, reconnect starts a NEW instance

**Verdict: PASS**

Round: `round-20261208T140420Z`
Pre-kill: State `RUNNING` / Reason `ok` / instance `inst-6424-5973fb92e4248eb8` / PID `25636`
Post-reconnect: State `RUNNING` / Reason `ok` / instance `inst-1fac-c7a5849b94a66651` / PID `8108`

## 1. Kill without touching refresh (`uia/ac02-01-kill-monitor.jsonl`, summary `uia/ac02-01-summary.json`)

- Pre-kill UI: `RUNNING` / `ok` / seq `575` (14:15:1xZ).
- `taskkill /PID 25636 /F` → returncode `0`, duration `248 ms`, started `2026-12-08T14:15:15Z`.
- Sampling was **pure UIA reads** (no clicks), every ~0.4 s, for 7 s: 12 usable samples.

| Elapsed after kill | State | Reason | Heartbeat Seq | Heartbeat At |
| --- | --- | --- | --- | --- |
| 155 ms | RUNNING | ok | 575 | 2026-12-08T14:15:15Z |
| **1212 ms** | **DISCONNECTED** | **connect_refused** | 576 | 2026-12-08T14:15:16Z |
| 3806 ms | DISCONNECTED | heartbeat_stale | 576 | 2026-12-08T14:15:16Z |
| ≥3958 ms (to 6.9 s) | DISCONNECTED values absent from the block; route switched | — | — | — |

Derived invariants (`ac02-01-summary.json`):

- `first_flip_ms = 1212` (≤ 5000 ms) ✔
- `first_flip_reason = connect_refused` (allowed set: connect_refused / heartbeat_stale / probe_timeout) ✔
- `states_after_flip = ["DISCONNECTED"]`, `any_running_after_flip = false` ✔ (no stale healthy)
- `seq_values_after_flip = ["576"]`, `heartbeat_at_after_flip = ["2026-12-08T14:15:16Z"]` → seq/at stopped growing ✔
- `ready_text_after_flip = false` → no `Ready` badge in the offline view ✔

Screenshot after the kill: `screenshots/ac02-02-disconnected.png` — page shows `Offline / Daemon Disconnected` + `daemon_state=DISCONNECTED`; `screenshots/ac02-04-disconnected-scrolled.png` + `uia/ac02-04-disconnected-health.json` show the Daemon Health block itself as `■ DISCONNECTED (disconnected) — reason: heartbeat_stale`, `Heartbeat Seq 576`, `Heartbeat At 2026-12-08T14:15:16Z`, `Uptime (ms) —` (uptime cleared, not stale) ✔

Observation: roughly 2.7 s after the flip the shell left the Diagnostics route and landed on `需求工作台` with the Offline panel. The client had to be re-navigated to `Dev / Diagnostics` before the reconnect click; no product judgement is made from this, it is recorded as behaviour.

## 2. `Start / Reconnect Daemon` (`uia/ac02-05-reconnect.json`)

The action row sits below the first viewport when the field list grows, so the content pane was scrolled until `Start / Reconnect Daemon` rect `[584,787]-[779,820]` was inside the window (window is `y 182..1021`). Click point `[681,803]` — a real click, not synthetic.

| Elapsed from click | State | Reason | Instance ID | PID | Parent PID | Seq |
| --- | --- | --- | --- | --- | --- | --- |
| 1638 ms | DISCONNECTED | heartbeat_stale | inst-6424-5973fb92e4248eb8 | 25636 | 12124 | 576 |
| **2137 ms** | **RUNNING** | **ok** | **inst-1fac-c7a5849b94a66651** | **8108** | 12124 | 0 |
| 3751 ms | RUNNING | ok | inst-1fac-c7a5849b94a66651 | 8108 | 12124 | 1 |

- State returned `RUNNING` within **≈0.75 s** of the click (≤ 5000 ms) ✔
- Instance ID changed `inst-6424-5973fb92e4248eb8` → `inst-1fac-c7a5849b94a66651` ✔ (new)
- PID changed `25636` → `8108` ✔ (new)
- Heartbeat restarted at `0` then `1` → genuinely a new daemon, not a revived one ✔

Screenshot: `screenshots/ac02-06-reconnected.png`.

## 3. Process proof (`process/ac02-02-proc.json`, `logs/ac02-03-pid-and-log-checks.txt`)

- `tasklist /FI "PID eq 25636"` → `信息: 没有运行的任务匹配指定标准。` (old daemon gone) ✔
- `tasklist /FI "PID eq 8108"` → `maestro-desktop.exe 8108 Console 1 ...` (new daemon alive) ✔
- CIM: PID `8108`, `ParentProcessId=12124`, command line contains `--daemon` ✔
- Log evidence of the flip: `logs/client-stdout.log` L(…) `[maestro-desktop] command=system.getStatus correlation_id=cid-18ef4ce3a23dd864-55 daemon_state=DISCONNECTED active_runs=0 reason=connect_refused` (and `-56` with `connect_refused`).
- `grep -c probe_protocol_error logs/client-stdout.log` → **0** ✔
