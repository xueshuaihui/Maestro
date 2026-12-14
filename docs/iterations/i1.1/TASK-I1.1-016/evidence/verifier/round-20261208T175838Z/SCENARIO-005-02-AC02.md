# CLIENT-TASK-I1.1-005-02 — TASK-I1.1-005 / AC-02 (A′ backfill)

**Scenario id:** `CLIENT-TASK-I1.1-005-02` (frozen id and operation text preserved)
**Operation (verbatim):** 从真实客户端界面操作并验证：注入失败迁移时客户端显示失败且不进入半可用状态（AC-02）
**Mode:** `diagnostics_path`
**Acceptance ref:** TASK-I1.1-005/AC-02
**Tested commit:** `e99a76e7da604012959697d3a6122d843e81dc85`
**backfill_for:** `TASK-I1.1-005` — **backfill_head_sha:** `e99a76e7da604012959697d3a6122d843e81dc85`
**Verdict: PASS** (one recorded restart-behaviour deviation, see below)

## Preconditions (met)

- Same client session as `CLIENT-TASK-I1.1-005-01`; main DB `READY` / `1.4.0`, 60 tables, Unstartable `no`
  (`scenarios/B02-baseline-fs.json`).
- Failure Injection block shows the fixed scratch target `…\diagnostics\failure-injection.db` (never the main DB), with
  `0001_initial.sql` / `syntax_error`; no injection DB or marker existed at baseline.

## Steps, expected vs actual

| # | UI step | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Record main baseline schema + table set | 1.4.0, 60 tables | exactly that (`B02-baseline-fs.json`); screenshot `B02-01-injection-failed.png` later shows the block | PASS |
| 2 | Open Failure Injection; confirm target ≠ main DB; click `Inject Failing Migration` | fixed scratch target; arm without IPC | target `…\diagnostics\failure-injection.db`; UI `Injection Armed`; log offset 112958→114114 contains 0 `command=db.migrate` lines | PASS |
| 3 | Click `Run Injected Migrate`; record code/message/cid | real failure with `DB_MIGRATION_FAILED` | `state=FAILED target=INJECTION_SCRATCH error_code=DB_MIGRATION_FAILED message=apply migration 0001_initial.sql: near ";": syntax error … retryable=false correlation_id=cid-18ef5a4cc0dff8e4-39` | PASS |
| 4 | Observe DB block | failure visible; injection not READY/usable; main READY | last result shows the failure; Injection DB State `UNSTARTABLE`, Last Injection Code `DB_MIGRATION_FAILED`, marker path; main DB State `READY` | PASS |
| 5 | Click `Refresh DB Status`; compare | main version/tables unchanged; injection empty + marker | main `READY`/1.4.0, tables 60/60, no changes; injection UNSTARTABLE; `compare.py` → `tables_equal: true` | PASS |
| 6 | Close and relaunch client; verify main DB and injection | main reports pre-injection schema; injection still UNSTARTABLE | close confirmed (client 25152 + daemon 21552 gone at `18:21:21Z`, orphan=false). Relaunch (client 5700); daemon stayed stopped (`shutdown_completed`) so the verifier used `Start / Reconnect Daemon` (one click missed after a scroll and was retried; daemon 4176 up), then `Refresh DB Status`: main `READY`/1.4.0/60 tables, injection `UNSTARTABLE` with the same `DB_MIGRATION_FAILED` marker — screenshots `B02-02-after-restart.png`, `B02-02b-after-restart-final.png` | PASS* |
| 7 | Log reconciliation | same cid, `outcome=error`, `code=DB_MIGRATION_FAILED`; no secrets | daemon + desktop lines carry `cid-18ef5a4cc0dff8e4-39` with `outcome=error code=DB_MIGRATION_FAILED`; sanitized log has 0 redactions and no token/secret (`logs/log-audit-005.json`) | PASS |

## Expected result vs actual

Expected: the failure is visible, the main DB schema version and table set are unchanged, the client does not come up
half-usable after restart (main still at the pre-injection version, injection still UNSTARTABLE), and the log correlates the
same cid with `outcome=error`.
Actual: all DB/file/log assertions hold. **PASS.**

### *Restart-behaviour deviation (recorded, not hidden)

After the graceful close, `daemon.json` is `stopped: true`; the relaunched client does not auto-start the daemon and shows
`DISCONNECTED (shutdown_completed)` until the operator clicks the in-app `Start / Reconnect Daemon` and refreshes DB status.
The verifier did exactly that before asserting the post-restart DB state. 016 explicitly excludes supervisor semantics, so the
frozen safety property (no half-usable startup) was judged; **if the gate owner requires automatic daemon startup, this
scenario would have to be FAIL**. Also recorded: the first `Start / Reconnect Daemon` click missed after wheel scrolling (the
control moved with the page); it was retried and succeeded — an automation hiccup, not a product observation.

## Evidence

- Screenshots: `screenshots/B02-01-injection-failed.png`, `B02-02-after-restart.png`, `B02-02b-after-restart-final.png`
- DOM/UIA: `uia/cdp-B02-baseline.json`, `cdp-B02-armed.json`, `cdp-B02-injection-result.json`, `cdp-B02-final.json`
- Filesystem: `scenarios/B02-baseline-fs.json`, `B02-after-injection-fs.json`, `B02-final2-fs.json`
- Process: `logs/close-sessions.md` (all closes; `process/close-session.json` is the final close)
- Log audit: `logs/log-audit-005.json`

## Correlation ids used

`cid-18ef5a4cc0dff8e4-39` (injection failure).
