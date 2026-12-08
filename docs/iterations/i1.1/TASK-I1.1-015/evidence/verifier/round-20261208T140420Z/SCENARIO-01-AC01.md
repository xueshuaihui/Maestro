# SCENARIO-01 · CLIENT-TASK-I1.1-015-01 · AC-01 — Daemon Health renders real IPC state

**Verdict: PASS**

Round: `round-20261208T140420Z`
App PID `12124` · Daemon PID `25636` (parent `12124`) · instance `inst-6424-5973fb92e4248eb8`
Commit (from UI `Build & Runtime`): `ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9` · Build ID `6b180dc0-ec829f2` · Contract `1.2.0` · Data Source `TAURI_IPC_REAL` · Mock Mode `DISABLED`

## Steps (real mouse via `scripts/act.py`, screenshot via `scripts/shotpy.py`)

1. Foregrounded window (`Tauri Window` / `Maestro Desktop Client`, HWND 68418) with `SwitchToThisWindow`.
2. Clicked sidebar `Dev / Diagnostics` (`ButtonControl` @ `[190,834]-[430,867]`) → `{"ok": true, ...}`.
3. Scrolled the content pane until the `Daemon Health` block and its actions were inside the viewport.
4. Recorded every field from the `Daemon Health` block (`scripts/health_snapshot.py` → `uia/ac01-01-health.json`).
5. `Refresh Health` clicked twice, ≥2 s apart (click1 @ 14:14:50Z, click2 @ 14:14:56Z).

## Daemon Health — verbatim (captured 2026-12-08T14:14:17Z, `uia/ac01-01-health.json`)

| Field | Value |
| --- | --- |
| Instance ID | `inst-6424-5973fb92e4248eb8` |
| PID | `25636` |
| Parent PID | `12124` |
| State | `RUNNING` |
| Reason | `ok` |
| Heartbeat Seq | `517` |
| Heartbeat At | `2026-12-08T14:14:16Z` |
| Started At | `2026-12-08T14:05:33Z` |
| Uptime (ms) | `523359` |
| Correlation ID | `cid-18ef4cd5aa5c2f40-2b` |

Banner: `● RUNNING (running) — reason: ok`. Screenshot: `screenshots/ac01-01-diagnostics.png`.

## Process proof (`process/ac01-01-proc.json`, `tasklist` decoded from cp936)

- `tasklist /FI "PID eq 25636" /V /FO CSV` → `maestro-desktop.exe,25636,Console,1,...` (exists).
- CIM `Win32_Process` 25636: `ParentProcessId=12124`, `CommandLine="...\maestro-desktop.exe" --daemon --runtime-dir C:\Users\xuesh\AppData\Local\local.maestro.desktop\runtime --parent-pid 12124 --session-id sess-12124-1a255f955ce` → contains `--daemon` and `--parent-pid 12124`. ✔

## Refresh Health ×2 — heartbeat strictly increasing, instance stable (`uia/ac01-02-refresh.json`)

| Sample | UTC | State | Heartbeat Seq | UI Correlation ID |
| --- | --- | --- | --- | --- |
| pre | 14:14:49Z | RUNNING | 548 | `cid-18ef4cdcff454f44-40` |
| post-1 | 14:14:52Z | RUNNING | 551 | `cid-18ef4cddb2758278-43` |
| post-2 | 14:14:58Z | RUNNING | 557 | `cid-18ef4cdf17b7e044-48` |

`548 < 551 < 557` → strictly increasing ✔; single distinct Instance ID across all samples → stable ✔.
Screenshot after refresh: `screenshots/ac01-02-after-refresh.png`.

## Log correlation — UI cid ↔ `[maestro-daemon] command=system.getStatus outcome=ok` (`logs/log-audit-ac01.json`)

Every UI cid was found verbatim, exactly twice (daemon line + desktop line):

- `cid-18ef4cd5aa5c2f40-2b` → L86 `[maestro-daemon] command=system.getStatus outcome=ok correlation_id=cid-18ef4cd5aa5c2f40-2b instance_id=inst-6424-5973fb92e4248eb8 heartbeat_seq=517 state=RUNNING`, L87 desktop echo.
- `cid-18ef4cdcff454f44-40` → L128/L129 (seq 548).
- `cid-18ef4cddb2758278-43` → L134/L135 (seq 551).
- `cid-18ef4cdf17b7e044-48` → L144/L145 (seq 557).
- `cid-18ef4cd5505fa620-2a` (cid visible in screenshot) → L84/L85 (seq 515).

Sanitized log: `logs/client-stdout.sanitized.log` (0 secret redactions). `grep -c probe_protocol_error logs/client-stdout.log` → **0**.

## Notes / observations (not criteria failures)

- The first UIA dump right after launch (`uia/01-initial.json`, and `03-front.json`) showed a partially hydrated page (7 → 53 nodes, no `Daemon Health`); the block appeared after re-navigation. Renders complete within ≈2 s. No product defect claimed, but a fresh-launch snapshot may need a settle delay.
