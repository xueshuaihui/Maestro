# CLIENT-TASK-I1.1-005-01 — TASK-I1.1-005 / AC-01 (A′ backfill)

**Scenario id:** `CLIENT-TASK-I1.1-005-01` (frozen id and operation text preserved)
**Operation (verbatim):** 从真实客户端界面操作并验证：空库创建、升级与备份恢复全部通过（AC-01）
**Mode:** `diagnostics_path`
**Acceptance ref:** TASK-I1.1-005/AC-01
**Tested commit:** `e99a76e7da604012959697d3a6122d843e81dc85`
**backfill_for:** `TASK-I1.1-005` — **backfill_head_sha:** `e99a76e7da604012959697d3a6122d843e81dc85`
**Verdict: PASS**

## Preconditions (met)

- TASK-I1.1-016 candidate Head SHA `e99a76e…` contains the 005 sqlite module; the same installed client as scenarios 01–03
  (installer sha256 `ADFF40012D3A957A699E40089E6FA6FB5A29B6F2B082A9ABC01AD57F31F164BA`).
- Windows 11 10.0.26200 x64 + WebView2 158.0.4370.61; UI Build & Runtime: Commit `e99a76e…`, Contract `1.5.0`,
  Data Source `TAURI_IPC_REAL`, Mock `DISABLED`.
- **Fresh profile**: before launch the verifier archived the previous DB artifacts to
  `archive/after-016-20261208T1819Z` (16 files, `archive/after-016-20261208T1819Z/ARCHIVE-MANIFEST.json`), then verified `maestro.db`, `backups/`,
  `migrations/`, `diagnostics/` were absent. UI reported DB State `NOT_INITIALIZED`, Backup Count `0`.
- Client launched via the same `launch.cmd`; UIA text items > 100; renderer child present.
- After relaunch the daemon was stopped (`shutdown_completed`); the verifier clicked the real `Start / Reconnect Daemon`
  control (new daemon instance `inst-5430-359509dcc8fbc3c3`, PID 21552, parent 25152) and then `Refresh DB Status`.

## Steps, expected vs actual

| # | UI step | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Enter Dev / Diagnostics, scroll to DB block | empty DB, count 0 | DB State `NOT_INITIALIZED`, Schema `—`, Latest `1.4.0`, count 0; screenshot `B01-00-fresh.png` | PASS |
| 2 | Click `Create / Migrate`; record schema version, applied count, cid | migration applies fully, version 1.4.0, applied>0, real cid | `state=MIGRATED target=MAIN schema_version=1.4.0 applied_count=3 waived_count=1 correlation_id=cid-18ef5a427090e164-15`; UI `READY`, Applied 3, Waived 1; screenshot `B01-01-migrated.png` | PASS |
| 3 | File-system confirmation | `maestro.db` really on disk | `…\local.maestro.desktop\maestro.db` 950272 B, `schema_meta.schema_version=1.4.0`, 60 tables; four migration files present (`0001 4c6540eb…`, `0002 9367dbc0…`, `0003 6907868d…`, `0004 91d19c66…`) | PASS |
| 4 | `tasklist` / CIM check of daemon PID vs UI | daemon alive; UI PID = real PID | UI PID 21552; `tasklist` shows `maestro-desktop.exe 21552`; CIM command line has `--daemon --parent-pid 25152` | PASS |
| 5 | Click `Backup Now`; record backup_id, path, size; open the file independently | backup file exists and is independently readable | `state=BACKED_UP backup_id=backup-v1_4_0-1796754029827246300 snapshot_bytes=950272 snapshot_sha256=13580ec3fd707f8eb3f298dab535d663386d5d438a0102b980f15ef4620c802d correlation_id=cid-18ef5a453fa26d2c-1f`; `.db` + `.meta` on disk with the same sha; read-only `sqlite3` open of the snapshot returned 60 tables and `schema_meta.schema_version=1.4.0` (`scenarios/B01-backup-probe.json`); screenshot `B01-02-backup.png` | PASS |
| 6 | Record current version, click `Create / Migrate` again (idempotency) | version unchanged, applied 0 | `state=NOOP target=MAIN schema_version=1.4.0 applied_count=0 waived_count=1 correlation_id=cid-18ef5a4706c71028-26`; count stays 1; screenshot `B01-03-noop.png` | PASS |
| 7 | Find the UI's last cid verbatim in the client stdout with `outcome=ok` | exact line | daemon `command=db.migrate outcome=ok … correlation_id=cid-18ef5a4706c71028-26 … applied=0` + desktop echo; earlier migrate/backup cids also reconcile (`logs/log-audit-005.json`, all 4 checks pass) | PASS |

## Expected result vs actual

Expected: empty DB creation succeeds, migrations all apply, the backup file really lands on disk and is independently readable,
repeated migrate is idempotent, and the UI correlation id matches the log verbatim.
Actual: all observed. **PASS.**

## Evidence

- Screenshots: `screenshots/B01-00-fresh.png`, `B01-01-migrated.png`, `B01-02-backup.png`, `B01-03-noop.png`
- DOM/UIA: `uia/cdp-B01-initial.json`, `cdp-B01-migrate.json`, `cdp-B01-backup.json`, `cdp-B01-noop.json`
- Filesystem: `scenarios/B01-before-migrate-fs.json`, `B01-after-migrate-fs.json`, `B01-after-backup-fs.json`,
  `B01-backup-probe.json`; final manifest `logs/final-file-manifest.json`
- Process: `process/B01-final.json` (UI PID 21552 = tasklist PID 21552)
- Log audit: `logs/log-audit-005.json`
- Profile archive: `archive/after-005-backfill-20261208T1822Z` (post-round copy)

## Correlation ids used

`cid-18ef5a427090e164-15` (migrate), `cid-18ef5a453fa26d2c-1f` (backup), `cid-18ef5a4706c71028-26` (NOOP migrate).
