# CLIENT-TASK-I1.1-005-01 — TASK-I1.1-005 / AC-01 (A′ backfill)

**Scenario id:** `CLIENT-TASK-I1.1-005-01` (frozen id and operation text preserved)
**Operation (verbatim):** 从真实客户端界面操作并验证：空库创建、升级与备份恢复全部通过（AC-01）
**Acceptance ref:** TASK-I1.1-005/AC-01
**Tested commit / backfill_head_sha:** `36e7ea8709b672f01394f798d203f07ef3d4497c`
**Verdict: PASS**

## Preconditions (met)

- Same installed client/build as 016 scenarios; MSI sha256 `973ad6b69d529149bae5d62de1e98c02716aece27d974589706228fe36a8a87e`;
  UI Commit `36e7ea8…`, Contract `1.5.0`, Data Source `TAURI_IPC_REAL`, Mock `DISABLED`.
- **Fresh profile**: the post-016 DB artifacts were moved (not deleted) into
  `archive/after-016-20261210T1459Z/` with `ARCHIVE-MANIFEST.json` (14 files). Before launch,
  `maestro.db`, `backups/`, `migrations/`, `diagnostics/` were absent; only `EBWebView/`, its
  backup and `runtime/` remained.
- Launch via the same explorer-forwarded `.cmd` channel; renderer PID 4764; UIA >100 text nodes
  after navigating to Dev / Diagnostics.
- Stale daemon required the in-app `Start / Reconnect Daemon`; new daemon
  `inst-27cc-ec5fd9f8a8677fd`, PID 10188, parent 28300.

## Steps, expected vs actual

| # | Real UI step | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Capture fresh DB block | `NOT_INITIALIZED`, count 0 | exactly that; Latest Schema `1.4.0`; `screenshots/B01-00-fresh.png` | PASS |
| 2 | Click `Create / Migrate` | MIGRATED 1.4.0, applied 3, waived 1, real cid | `state=MIGRATED target=MAIN schema_version=1.4.0 applied_count=3 waived_count=1 correlation_id=cid-18efec7f221afd4c-1f`; screenshot `B01-01-migrated.png` | PASS |
| 3 | File-system check | real db + four migration files, schema 1.4.0 | `maestro.db` 950272 B, 60 tables, schema `1.4.0`, four migrations with sha256; `scenarios/B01-after-migrate-fs.json` | PASS |
| 4 | Daemon PID cross-check | UI PID = real process | UI PID 10188; `tasklist` shows `maestro-desktop.exe 10188`; `process/B01-tasklist.json` | PASS |
| 5 | Click `Backup Now` | backup id/path/bytes/sha, files on disk | `backup-v1_4_0-1796914842698046500`, 950272 B, sha `b98e683d90e67ca3fd6ecfb8d96a4946762066715782e334acda37548327431e`, cid `cid-18efec8768f72008-39`; `.db`/`.meta` present; screenshot `B01-02-backup.png` | PASS |
| 6 | Independently read the backup | read-only sqlite opens it with schema 1.4.0 / 60 tables | `scenarios/B01-backup-probe.json` reports 60 tables and `schema_meta.schema_version=1.4.0` | PASS |
| 7 | Click `Create / Migrate` again | NOOP, applied 0, version unchanged | `state=NOOP … applied_count=0 waived_count=1 correlation_id=cid-18efec8fab66cd00-52`; screenshot `B01-03-noop.png` | PASS |
| 8 | Log audit | migrate/backup/noop cids each have daemon + desktop lines | backfill audit 4/4 overall (3 for 005-01 + 1 for 005-02); 0 redactions (`logs/log-audit-backfill_005.json`) | PASS |

## Expected result vs actual

Empty DB creation, migration, real backup file, independent readability, idempotent repeat migrate
and verbatim cid reconciliation were all observed. **PASS.**

## Evidence

- Screenshots: `screenshots/B01-00-fresh.png`, `B01-01-migrated.png`, `B01-02-backup.png`, `B01-03-noop.png`
- Renderer/DOM: `uia/cdp-B01-initial.json`, `cdp-B01-migrate.json`, `cdp-B01-backup.json`,
  `cdp-B01-backup-probe.json`, `cdp-B01-noop.json`
- Filesystem: `scenarios/B01-before-migrate-fs.json`, `B01-after-migrate-fs.json`,
  `B01-after-backup-fs.json`, `B01-backup-probe.json`
- Process: `process/B01-initial.json`, `B01-tasklist.json`
- Action trace: `scenarios/B01-trace.json`; profile archive `archive/after-016-20261210T1459Z/`
- Correlation ids (005-01): `cid-18efec7f221afd4c-1f`, `cid-18efec8768f72008-39`,
  `cid-18efec8fab66cd00-52`
