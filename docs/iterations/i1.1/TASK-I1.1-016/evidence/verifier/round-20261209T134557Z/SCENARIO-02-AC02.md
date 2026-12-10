# CLIENT-TASK-I1.1-016-02 — AC-02

**Scenario id:** `CLIENT-TASK-I1.1-016-02`
**Mode:** `diagnostics_path`
**Acceptance ref:** AC-02
**Tested commit:** `36e7ea8709b672f01394f798d203f07ef3d4497c` (same session as 016-01)
**Verdict: PASS** (with the recorded restart-behaviour deviation)

## Preconditions (met)

- Same client session as 016-01; main DB `READY` / `1.4.0`, 60 tables, Unstartable `no`
  (`scenarios/S02-baseline-fs.json`).
- Failure Injection shows fixed scratch target
  `C:\Users\xuesh\AppData\Local\local.maestro.desktop\diagnostics\failure-injection.db`,
  different from `…\maestro.db`; injection migration `0001_initial.sql`, kind `syntax_error`;
  initial state `NOT_INITIALIZED`, no marker.

## Steps, expected vs actual

| # | Real UI step | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Record main baseline | READY / 1.4.0 / T=60 / no | exactly that; Backup Count 2; `screenshots/S02-01-baseline.png` | PASS |
| 2 | Scroll to Failure Injection, record target | scratch DB ≠ main; initial state | exact target above; `Injection DB State=NOT_INITIALIZED` | PASS |
| 3 | Click `Inject Failing Migration` | armed, no `db.migrate` yet | `Injection Armed`; 0 `command=db.migrate` lines from offset 82246 | PASS |
| 4 | Click `Run Injected Migrate` | `FAILED`, `DB_MIGRATION_FAILED`, scratch target, cid | `state=FAILED target=INJECTION_SCRATCH error_code=DB_MIGRATION_FAILED message=apply migration 0001_initial.sql: near ";": syntax error … retryable=false correlation_id=cid-18efec3a3f4dff58-134`; screenshot `S02-02-injection-failed.png` | PASS |
| 5 | Observe both blocks | injection UNSTARTABLE, main still READY | `Injection DB State=UNSTARTABLE`, code `DB_MIGRATION_FAILED`, marker path shown; main `READY` | PASS |
| 6 | File-system/sqlite check | scratch DB exists, SQLite header, 0 tables, marker with code | 4096 B scratch DB, no `schema_meta`, marker 258 B containing `code=DB_MIGRATION_FAILED`; hashes in `scenarios/S02-after-injection-fs.json` | PASS |
| 7 | Click `Refresh DB Status` | main unchanged; injection still UNSTARTABLE | main READY/1.4.0/60 tables; injection unchanged; screenshot `S02-02b-after-refresh.png` | PASS |
| 8 | Real close, relaunch via the same forwarded `.cmd` channel, navigate, reconnect daemon, refresh | main still READY/1.4.0/T=60; injection still UNSTARTABLE; no half-usable startup | close at 14:56:08Z, orphan=false (`process/close-session.json`); relaunch client 4340 / daemon 19436; after the in-app `Start / Reconnect Daemon` + `Refresh DB Status`, main READY/1.4.0/60 tables, injection UNSTARTABLE with marker — screenshot `S02-03-after-restart.png`; `compare.py` → `tables_equal: true` | PASS* |
| 9 | Log audit | injection cid = daemon `outcome=error code=DB_MIGRATION_FAILED` + desktop echo | 1/1 check pass (`logs/log-audit-s02.json`), 0 redactions | PASS |

## Expected result vs actual

The injected migration failed for real, the scratch DB is unstartable with zero tables and a
marker, the main DB version/table set/availability are unchanged before and after a real client
restart, and the cid reconciles. **PASS.**

### *Restart-behaviour deviation

After a graceful close, `daemon.json` is `stopped: true`; the relaunched client shows
`DISCONNECTED (shutdown_completed)` and the DB block stays `—` until the operator clicks the real
`Start / Reconnect Daemon` control and then `Refresh DB Status`. The verifier used those in-app
controls before asserting the frozen safety property. 016 explicitly excludes supervisor
semantics; if the gate owner reads "relaunch" as requiring automatic daemon startup, this scenario
would have to be reclassified as FAIL. Recorded verbatim in `run-metadata.json`.

## Evidence

- Screenshots: `screenshots/S02-01-baseline.png`, `S02-02-injection-failed.png`,
  `S02-02b-after-refresh.png`, `S02-03-after-restart.png`
- Renderer/DOM: `uia/cdp-s02-baseline.json`, `cdp-s02-armed.json`, `cdp-s02-injection-run.json`,
  `cdp-s02-after-refresh.json`, `cdp-s02-after-restart.json`
- Filesystem: `scenarios/S02-baseline-fs.json`, `S02-after-injection-fs.json`,
  `S02-after-refresh-fs.json`, `S02-after-restart-fs.json`
- Process: `process/S02-before-close.json`, `S02-after-close.json`, `S02-restart-process.json`,
  `logs/close-sessions.md`
- Log audit: `logs/log-audit-s02.json`
- Correlation id: `cid-18efec3a3f4dff58-134`
