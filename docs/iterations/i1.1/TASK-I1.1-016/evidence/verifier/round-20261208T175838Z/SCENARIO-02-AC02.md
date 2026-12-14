# CLIENT-TASK-I1.1-016-02 — AC-02

**Scenario id:** `CLIENT-TASK-I1.1-016-02`
**Mode:** `diagnostics_path` (real Tauri client → Dev / Diagnostics → Failure Injection (diagnostics only))
**Acceptance ref:** AC-02
**Tested commit:** `e99a76e7da604012959697d3a6122d843e81dc85` (same client/build as scenario -01)
**Verdict: PASS** (one recorded restart-behaviour deviation, see below)

## Preconditions (met)

- Same client session as `CLIENT-TASK-I1.1-016-01`; main DB `READY` / `1.4.0`, 60 tables, Unstartable `no`
  (baseline `scenarios/S02-baseline-fs.json`).
- Failure Injection block shows fixed Target Database
  `C:\Users\xuesh\AppData\Local\local.maestro.desktop\diagnostics\failure-injection.db`
  — asserted different from `…\maestro.db`; Injection DB State `NOT_INITIALIZED`, no marker existed at baseline.
- Frozen injection migration: `0001_initial.sql`, Failure Kind `syntax_error`.

## Steps, expected vs actual

| # | UI step (real mouse) | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Record main baseline | `READY`, 1.4.0, T=60, Unstartable no | exactly that; Backup Count 2; screenshot `S02-01-baseline.png` | PASS |
| 2 | Scroll to Failure Injection; record target | fixed scratch DB ≠ main DB; initial state | Target `…\diagnostics\failure-injection.db`; state `NOT_INITIALIZED`; migration `0001_initial.sql`; kind `syntax_error` | PASS |
| 3 | Click `Inject Failing Migration` | UI armed; no `db.migrate` IPC yet | `Injection Armed`; Injection Migration `0001_initial.sql`; Failure Kind `syntax_error`; log offset 48964→50414 contains 0 `command=db.migrate` lines | PASS |
| 4 | Click `Run Injected Migrate` | `state=FAILED`, `error_code=DB_MIGRATION_FAILED`, target `INJECTION_SCRATCH`, message contains syntax error, cid | `state=FAILED target=INJECTION_SCRATCH error_code=DB_MIGRATION_FAILED message=apply migration 0001_initial.sql: near ";": syntax error … retryable=false correlation_id=cid-18ef59fbdd8b1290-bc` | PASS |
| 5 | Observe both DB states | injection `UNSTARTABLE`, no READY; main still `READY` | Injection DB State `UNSTARTABLE`, Last Injection Code `DB_MIGRATION_FAILED`, Unstartable Marker path shown; main DB State `READY`; screenshot `S02-02-injection-failed.png` | PASS |
| 6 | File-system + sqlite check of scratch DB | file exists with SQLite header; 0 tables; no `schema_meta`; marker contains `code=DB_MIGRATION_FAILED` | 4096 B, header `SQLite format 3`, `sqlite_master` empty, no `schema_meta`; marker 258 B `code=DB_MIGRATION_FAILED` + detail; hashes recorded in `scenarios/S02-after-injection-fs.json` | PASS |
| 7 | Click `Refresh DB Status` | main unchanged (READY/1.4.0/60 tables); injection still UNSTARTABLE | exactly that; new cid `cid-18ef5a029027a28c-d1`; screenshot `S02-02b-after-refresh.png` | PASS |
| 8 | Close window; wait for shell exit; relaunch with same `launch.cmd`; enter Dev / Diagnostics | daemon process gone after close; restart shows main DB state; injection still UNSTARTABLE | close confirmed client 26864 + daemon 17296 gone at `18:15:57Z` (`process/close-session.json`, orphan=false). On relaunch client 14508 came up with the daemon **stopped** (`shutdown_completed`); after clicking the real `Start / Reconnect Daemon` control, daemon 14412 came up and `Refresh DB Status` reported main `READY`/`1.4.0`/60 tables, injection `UNSTARTABLE`, marker still present — screenshot `S02-03-after-restart.png` | PASS* |
| 9 | Log reconciliation of the injection cid | daemon `command=db.migrate outcome=error code=DB_MIGRATION_FAILED correlation_id=<cid>` + desktop echo | exactly 2 lines, same cid `cid-18ef59fbdd8b1290-bc` (`logs/log-audit-s02.json`, `all_pass: true`) | PASS |
| 10 | No secrets in log/DB | none | sanitized log has 0 redactions and no token/secret match | PASS |

## Expected result vs actual

Expected: the injected migration fails for real and is shown as `DB_MIGRATION_FAILED`; the scratch DB is marked unstartable with
zero tables and stays unusable after restart; the main DB version/table set/availability are completely unchanged; both pre- and
post-restart states reconcile by correlation id.

Actual: all DB/state/file/log assertions hold. **PASS.**

### *Restart-behaviour deviation (recorded, not hidden)

The frozen step says only “close, relaunch, enter Dev / Diagnostics, record main DB state”. On this machine a graceful close
leaves `daemon.json` with `stopped: true`, and a relaunched client **does not auto-start the daemon** — it shows
`DISCONNECTED (shutdown_completed)` and the DB block stays `—` until the operator uses the in-app `Start / Reconnect Daemon`
then `Refresh DB Status`. The verifier used those real controls and then executed the DB-state assertion (main READY, injection
UNSTARTABLE). 016's plan explicitly excludes 003/017 supervisor semantics, so the verifier judges the frozen safety property
(restart does not come up half-usable) rather than daemon auto-start. **If the gate owner reads “restart” as requiring an
automatic daemon start, this scenario would have to be reclassified as FAIL against 016** — the observed behaviour is recorded
verbatim in `run-metadata.json` (`verifier_deviations`, `known_observations`).

## Evidence

- Screenshots: `screenshots/S02-01-baseline.png`, `S02-02-injection-failed.png`, `S02-02b-after-refresh.png`,
  `S02-03-after-restart.png`
- DOM/UIA: `uia/cdp-s02-baseline.json`, `cdp-s02-armed.json`, `cdp-s02-injection-run.json`, `cdp-s02-after-refresh.json`,
  `cdp-s02-after-restart.json`
- Filesystem: `scenarios/S02-baseline-fs.json`, `S02-after-injection-fs.json`, `S02-after-refresh-fs.json`,
  `S02-after-restart-fs.json`
- Process: `process/S02-restart-process.json` (relaunched client), `process/S02-restart-after-start.json` (daemon 14412 up), `logs/close-sessions.md` (close timeline)
- Log audit: `logs/log-audit-s02.json`

## Correlation ids used

`cid-18ef59fbdd8b1290-bc` (injection failure); refresh/getStatus cids `cid-18ef5a029027a28c-d1`, `cid-18ef5a140df7645c-1e`.
