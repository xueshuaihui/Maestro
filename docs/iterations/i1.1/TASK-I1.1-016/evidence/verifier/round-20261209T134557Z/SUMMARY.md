# TASK-I1.1-016 · G-CLIENT · Verifier round `round-20261209T134557Z`

Independent client-operation verification of **TASK-I1.1-016** and, by approved A′, the **backfill**
of **TASK-I1.1-005**'s deferred G-CLIENT, against the real Maestro Desktop Client built from PR head
`36e7ea8709b672f01394f798d203f07ef3d4497c`.

Client under test: MSI sha256
`973ad6b69d529149bae5d62de1e98c02716aece27d974589706228fe36a8a87e`; installed exe sha256
`06a786196923ec2ebfde2c8ea46879bab59139a730f6dc9e8e899309c2f1f5dc`. UI `Build & Runtime` reports
Commit `36e7ea8709b672f01394f798d203f07ef3d4497c`, Build ID `6b1ab5d1-36e7ea8`, Contract Version
**1.5.0**, Data Source `TAURI_IPC_REAL`, Mock Mode `DISABLED`. Windows 11 `10.0.26200` x64,
WebView2 `158.0.4370.61`, 1920×1200.

All operations were real mouse clicks/checkbox/radio interactions in the installed Tauri window
(class `Tauri Window`, title `Maestro Desktop Client`). Observations came from the real WebView2
renderer DOM via CDP, the UIA tree, GDI screenshots, Win32 process data and read-only sqlite file
inspection. No Tauri IPC was invoked directly and no mock was used.

## Verdicts

| Scenario | Acceptance | Verdict |
| --- | --- | --- |
| CLIENT-TASK-I1.1-016-01 | AC-01 — create / migrate / backup / restore through real IPC with correlation_id | **PASS** |
| CLIENT-TASK-I1.1-016-02 | AC-02 — injected failing migration visible, no half-usable DB | **PASS** |
| CLIENT-TASK-I1.1-016-03 | AC-03 — restore only after second confirmation, bound to backup_id/expected_version/idempotency_key, auto pre-restore backup, cid audit | **PASS** |
| CLIENT-TASK-I1.1-005-01 | TASK-I1.1-005/AC-01 — empty DB create / migrate / backup (fresh profile) | **PASS** |
| CLIENT-TASK-I1.1-005-02 | TASK-I1.1-005/AC-02 — injected failure leaves client not half-usable | **PASS** |

**tested_commit_sha** = `36e7ea8709b672f01394f798d203f07ef3d4497c`, equal to the PR head supplied
for this task. **backfill_head_sha** = `36e7ea8709b672f01394f798d203f07ef3d4497c`, measured on the
same installed build, not copied from TASK-I1.1-005.

## Headline evidence

1. **016-01** — fresh profile `NOT_INITIALIZED` → `MIGRATED 1.4.0 / applied 3 / waived 1`
   (`cid-18efebf5c3e35c80-63`), 950272 B `maestro.db`, 60 tables and four migration files. Re-migrate
   was `NOOP`; same-key replay was `IDEMPOTENT_REPLAY`. Backup B1
   `backup-v1_4_0-1796914328192772700` (sha `840eec21…`) landed on disk; backup replay did not add a
   second file. Disabled `Confirm Restore` sent 0 `db.restore` requests; the confirmed restore
   created pre-restore B2 and reported `RESTORED` with `cid-18efec286d1f2270-ff`.
2. **016-02** — arming emitted no `db.migrate`; `Run Injected Migrate` returned
   `DB_MIGRATION_FAILED` (`cid-18efec3a3f4dff58-134`). The scratch DB is 4096 B with 0 tables and a
   258 B `.unstartable` marker; main DB stayed `READY`/1.4.0/60 tables before and after a real
   restart (`tables_equal: true`).
3. **016-03** — dialog bound B1 / 1.4.0 with read-only expected version; disabled confirm sent 0
   requests; confirmed restore produced B3 and `RESTORED` (`cid-18efec5c23b78d28-36`); same-key
   replay produced `IDEMPOTENT_REPLAY` (`cid-18efec664400f63c-55`) with no third backup. B1 sha and
   the 60-table/1.4.0 main DB were unchanged.
4. **005-01** — fresh profile after archiving the 016 artifacts: `MIGRATED`
   (`cid-18efec7f221afd4c-1f`), real 60-table db, UI daemon PID 10188 = `tasklist`; backup
   `backup-v1_4_0-1796914842698046500` independently opened read-only (60 tables, 1.4.0); repeat
   migrate `NOOP`.
5. **005-02** — scratch injection `DB_MIGRATION_FAILED` (`cid-18efec9f0503d1a0-80`); main 60 tables /
   1.4.0 unchanged and injection still `UNSTARTABLE` after restart.
6. **Correlation ids** — all 13 UI-visible DB-command cids reconcile verbatim with exactly one
   `[maestro-daemon]` audit line and one `[maestro-desktop]` echo: 6/6 (016-01), 1/1 (016-02),
   2/2 (016-03), 4/4 (005 backfill). Sanitized stdout: 1257 lines, 0 redactions, no
   token/secret/api-key/password/authorization/bearer string. Replay daemon lines correctly show
   `outcome=idempotent_replay`; desktop lines log transport success (`outcome=ok`).

## Recorded limitations / deviations

- **Host launch**: the verbatim `launch.cmd`/`forward.cmd` pair copied from round 1 failed twice
  (14:43:27Z, 14:45:10Z) with no app process, no renderer and no window. A marker probe proved the
  forwarding channel works; a marked `.cmd` pair using the same `cmd start` → `explorer.exe` chain,
  EXE, log path and WebView2 debug argument produced a healthy renderer and 229 UIA text nodes. All
  evidence comes from that channel. This is a host-launch issue, not a product finding
  (`logs/host-launch-history.md`).
- **Daemon restart**: after every graceful close, `daemon.json` is `stopped: true`; a relaunched
  client requires the in-app `Start / Reconnect Daemon` and then `Refresh DB Status` before the DB
  block populates. Those real controls were used before the frozen restart assertions. If the gate
  owner requires automatic daemon start, 016-02 and 005-02 would need reclassification as FAIL;
  016 excludes supervisor semantics.
- **UI polling cids**: `Refresh DB Status` shows client-local poll correlation ids that have no
  daemon audit line; they are not counted in the 13 DB-command reconciliations.
- **016-03 scope**: the two extra disposable-backup negative manipulations used in the earlier
  round (edited expected_version / deleted backup id) are not frozen steps in this task card and
  were not repeated; the frozen confirmation/binding/replay path was exercised in full.
- **macOS**: no host or CI runner available; Windows x64 + WebView2 is the tested platform scope.

## Files

```
run-metadata.json, SUMMARY.md
SCENARIO-01-AC01.md, SCENARIO-02-AC02.md, SCENARIO-03-AC03.md,
SCENARIO-005-01-AC01.md, SCENARIO-005-02-AC02.md
logs/client-stdout.log                  raw captured stdout (client + daemon lines)
logs/client-stdout.sanitized.log        1257 lines, 0 redactions
logs/log-audit-s01.json, log-audit-s02.json, log-audit-s03.json, log-audit-backfill_005.json
logs/final-audit-summary.json, final-file-manifest.json, daemon-final-redacted.json
logs/close-sessions.md, host-launch-history.md, environment.json
uia/                                    raw UIA dumps + renderer DOM captures (cdp-*.json)
screenshots/                            S01-…, S02-…, S03-…, B01-…, B02-…
scenarios/                              action traces, per-step DOM/fs probes, audit specs
process/                                Win32_Process CIM snapshots and close timelines
archive/after-016-20261210T1459Z/       pre-backfill artifacts + hash manifest
archive/after-005-backfill-20261210T1504Z/ final artifact copy
scripts/                                verifier scripts used for this round
```

No commit or push was made. Generated permission files already modified by the pre-round build were
left untouched.
