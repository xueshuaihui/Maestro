# CLIENT-TASK-I1.1-005-02 — TASK-I1.1-005 / AC-02 (A′ backfill)

**Scenario id:** `CLIENT-TASK-I1.1-005-02` (frozen id and operation text preserved)
**Operation (verbatim):** 从真实客户端界面操作并验证：注入失败迁移时客户端显示失败且不进入半可用状态（AC-02）
**Acceptance ref:** TASK-I1.1-005/AC-02
**Tested commit / backfill_head_sha:** `36e7ea8709b672f01394f798d203f07ef3d4497c`
**Verdict: PASS** (with the recorded restart-behaviour deviation)

## Preconditions (met)

- Same fresh-profile session as 005-01; main DB `READY` / `1.4.0`, 60 tables; one backup.
- Failure Injection target is the fixed scratch DB
  `…\local.maestro.desktop\diagnostics\failure-injection.db`, different from the main DB;
  initial state `NOT_INITIALIZED`; `0001_initial.sql` / `syntax_error`.

## Steps, expected vs actual

| # | Real UI step | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Record main baseline + scratch target | 1.4.0 / 60 tables, scratch ≠ main | exactly that; `scenarios/B02-baseline-fs.json` | PASS |
| 2 | Click `Inject Failing Migration` | armed, no IPC yet | `Injection Armed`; 0 `command=db.migrate`/`db.migrate` lines from offset 105000 (trace records 0) | PASS |
| 3 | Click `Run Injected Migrate` | `DB_MIGRATION_FAILED`, cid, no half-usable DB | `state=FAILED target=INJECTION_SCRATCH error_code=DB_MIGRATION_FAILED message=apply migration 0001_initial.sql: near ";": syntax error … retryable=false correlation_id=cid-18efec9f0503d1a0-80` | PASS |
| 4 | Observe both blocks | injection UNSTARTABLE, main READY | injection `UNSTARTABLE`, code `DB_MIGRATION_FAILED`, marker path shown; main `READY`/1.4.0 | PASS |
| 5 | Refresh + file-system check | main unchanged; scratch 0 tables + marker | main READY/1.4.0/60 tables; scratch 4096 B, no `schema_meta`; marker 258 B with `code=DB_MIGRATION_FAILED`; `compare.py` → `tables_equal: true` | PASS |
| 6 | Real close, relaunch via same channel, reconnect daemon, refresh | main still 1.4.0/60 tables; injection still UNSTARTABLE | close at 15:03:14Z, orphan=false; relaunch client 5672 / daemon 14624; after in-app reconnect + refresh, main READY/1.4.0/60 tables, injection UNSTARTABLE with marker — `screenshots/B02-02-after-restart.png`, `scenarios/B02-final2-fs.json` | PASS* |
| 7 | Log audit | injection cid = daemon `outcome=error code=DB_MIGRATION_FAILED` + desktop echo | 1/1 backfill check pass (`logs/log-audit-backfill_005.json`), 0 redactions | PASS |

## Expected result vs actual

The injected migration failed for real, the scratch DB stayed unstartable with zero tables and a
marker, the main DB version/table set/availability were unchanged before and after restart, and
the failure cid reconciles. **PASS.**

### *Restart-behaviour deviation

As in 016-02, a graceful close leaves `daemon.json` `stopped: true`; the relaunched client requires
the real `Start / Reconnect Daemon` control and `Refresh DB Status` before the DB block is populated.
Those in-app controls were used before asserting the frozen safety property. If the gate owner
requires automatic daemon startup on relaunch, this scenario would have to be reclassified as FAIL.

## Evidence

- Screenshot: `screenshots/B02-02-after-restart.png` (the failed-injection state is preserved in the renderer capture `uia/cdp-B02-injection-result.json`)
- Renderer/DOM: `uia/cdp-B02-baseline.json`, `cdp-B02-armed.json`, `cdp-B02-injection-result.json`,
  `cdp-B02-after-refresh.json`, `cdp-B02-final.json`
- Filesystem: `scenarios/B02-baseline-fs.json`, `B02-after-injection-fs.json`,
  `B02-after-refresh-fs.json`, `B02-final2-fs.json`
- Process: `process/B02-before-close.json`, `B02-after-close.json`, `B02-restart-process.json`
- Action trace: `scenarios/B02-trace.json`
- Log audit: `logs/log-audit-backfill_005.json`; correlation id `cid-18efec9f0503d1a0-80`
