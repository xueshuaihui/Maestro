# TASK-I1.1-015 · G-CLIENT · Verifier round `round-20261208T140420Z`

Independent client-operation verification against the **real** Maestro Desktop Client
(`maestro-desktop.exe`, commit `ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9`, UI `Build & Runtime` shows
`Data Source TAURI_IPC_REAL`, `Mock Mode DISABLED`, `Contract 1.2.0`).
All interactions were real mouse/keyboard events; every observation was read back through UIA and screenshots.

## Verdicts

| Scenario | Acceptance | Verdict |
| --- | --- | --- |
| CLIENT-TASK-I1.1-015-01 | AC-01 — Daemon Health shows real IPC status/heartbeat, refresh advances seq, cid reconciles with the daemon log | **PASS** |
| CLIENT-TASK-I1.1-015-02 | AC-02 — killing the real daemon flips the UI to DISCONNECTED with a reason, no stale healthy, reconnect yields a NEW instance + NEW PID | **PASS** |
| CLIENT-TASK-I1.1-015-03 | AC-03 — Shutdown Daemon result + correlation id reconciled across UI / desktop log / daemon log, second call is idempotent | **PASS** |

## Headline evidence

1. **AC-01** — `Dev / Diagnostics` → `Daemon Health` renders
   `inst-6424-5973fb92e4248eb8`, `PID 25636`, `Parent PID 12124`, `State RUNNING`, `Reason ok`,
   `Heartbeat Seq 517`, `Heartbeat At 2026-12-08T14:14:16Z`, `Started At 2026-12-08T14:05:33Z`,
   `Uptime 523359 ms`, `Correlation ID cid-18ef4cd5aa5c2f40-2b`.
   `tasklist` proves PID 25636 exists; its command line carries `--daemon --parent-pid 12124`.
   Two `Refresh Health` clicks 6 s apart moved the sequence `548 → 551 → 557` (strictly increasing) with a stable instance id,
   and each UI cid appears verbatim on a `[maestro-daemon] command=system.getStatus outcome=ok` line plus its `[maestro-desktop]` echo.
2. **AC-02** — `taskkill /PID 25636 /F` (rc 0, 248 ms) with **no** refresh click: 12 pure-UIA samples show the flip
   to `DISCONNECTED` at **1212 ms** with `connect_refused`, later `heartbeat_stale`; after the flip there is no `RUNNING`,
   no `Ready` badge, and `Heartbeat Seq`/`Heartbeat At` freeze at `576` / `14:15:16Z`. `Start / Reconnect Daemon`
   returns `RUNNING`/`ok` in **≈0.75 s** with **new** instance `inst-1fac-c7a5849b94a66651` and **new** PID `8108` (parent 12124),
   while `tasklist` shows 25636 gone and 8108 present with `--daemon`.
3. **AC-03** — `Shutdown Daemon` → `STOPPED` / `shutdown_completed` in **≈212 ms**, `Shutdown Result STOPPED`,
   message `daemon stopped by system.shutdown`, visible `Shutdown Correlation ID cid-18ef4cfe4fca4174-9a`, which appears verbatim on
   `[maestro-daemon] command=system.shutdown outcome=ok …` and `[maestro-desktop] command=system.shutdown outcome=ok …`
   (exactly 2 such lines in the whole capture). PID 8108 is gone. A second click yields
   `ALREADY_STOPPED` / `daemon is not running (shutdown_completed)` with cid `cid-18ef4d049017a0e0-ae` and logs only
   `outcome=already_stopped` — no second `outcome=ok`, PID still gone.
4. `probe_protocol_error` occurrences in the captured stdout: **0**.

## Files

```
SCENARIO-01-AC01.md  SCENARIO-02-AC02.md  SCENARIO-03-AC03.md  run-metadata.json  SUMMARY.md
logs/client-stdout.log                 (raw, GBK-free, no secrets)
logs/client-stdout.sanitized.log       (sanitized copy)
logs/log-audit-ac01.json               (5 UI cids ↔ getStatus outcome=ok)
logs/log-audit-ac03.json               (shutdown cid pair)
logs/log-audit-ac03-final.json         (after second click: ok count stays 2)
logs/ac02-03-pid-and-log-checks.txt    logs/ac03-02-pid-gone.txt   logs/ac03-03-pid-gone.txt
logs/ac03-04-final-process-state.txt   (daemon.json with token [REDACTED])
uia/ac01-01-health.json  uia/ac01-02-refresh.json  uia/ac02-01-kill-monitor.jsonl  uia/ac02-01-summary.json
uia/ac02-02-disconnected.json  uia/ac02-04-disconnected-health.json  uia/ac02-05-reconnect.json
uia/ac03-01-shutdown.json  uia/ac03-03-second-shutdown.json
process/ac01-01-proc.json  process/ac02-02-proc.json
screenshots/ac01-01-diagnostics.png  ac01-02-after-refresh.png  ac02-02-disconnected.png
screenshots/ac02-04-disconnected-scrolled.png  ac02-06-reconnected.png
screenshots/ac03-01-pre-shutdown.png  ac03-02-stopped.png  ac03-03-already-stopped.png
```

## Observations (not scored)

- The very first UIA read after launch sees a partially hydrated page (7 / 53 nodes); `Daemon Health` appears after a settle or a re-navigation. Verifier scripts now wait for the full field set.
- ~2.7 s after the daemon dies the shell switches from `Dev / Diagnostics` to the workbench Offline panel; the verifier re-navigated before reconnecting.
- Action buttons drop below the fold once the field list grows; scrolling is required before clicking them.
- A peer verifier round (`round-20261208T141800Z`) launched its own client (PID 14328) at 14:18:31Z. It was left untouched and is not an orphan of this round.
- This round's shell (PID 12124) was closed at the end; `daemon.json` reports `stopped: true` for `inst-1fac-c7a5849b94a66651`; no `--daemon` child of 12124 remains. Nothing was uninstalled or committed.
