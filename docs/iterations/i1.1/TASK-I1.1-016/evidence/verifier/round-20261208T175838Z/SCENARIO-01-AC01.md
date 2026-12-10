# CLIENT-TASK-I1.1-016-01 — AC-01

**Scenario id:** `CLIENT-TASK-I1.1-016-01`
**Mode:** `diagnostics_path` (real Tauri client → Dev / Diagnostics → Database (diagnostics))
**Acceptance ref:** AC-01
**Tested commit:** `e99a76e7da604012959697d3a6122d843e81dc85`
**Client build:** UI shows Commit `e99a76e7da604012959697d3a6122d843e81dc85`, Build ID `6b1845de-e99a76e`,
Contract Version `1.5.0`, App `maestro-desktop` `0.1.0`, Data Source `TAURI_IPC_REAL`, Mock Mode `DISABLED`.
**Verdict: PASS**

## Preconditions (met)

| Precondition | Evidence |
| --- | --- |
| Head SHA = `e99a76e…`, MSI installed | `run-metadata.json` → build/install; UI Build & Runtime block |
| Windows 10/11 x64 + WebView2 | Windows 11 10.0.26200 x64, WebView2 158.0.4370.61 |
| Fresh profile: no `maestro.db`, `backups/`, `migrations/`, `diagnostics/` | verified absent before launch; initial DB State `NOT_INITIALIZED`, Backup Count `0` |
| Real window / renderer / UIA | window class `Tauri Window`, title `Maestro Desktop Client`; UIA text items 198 (304 UIA nodes); `msedgewebview2.exe --type=renderer` child present |
| Daemon reachable | instance `inst-4390-99055bf0e9dcde4e`, PID 17296, parent 26864 |

A stale `daemon.json` from a pre-round session made the first status `DISCONNECTED/heartbeat_stale`; the verifier used the real
`Start / Reconnect Daemon` control and a new daemon came up (recorded deviation, not scored).

## Steps, expected vs actual

| # | UI step (real mouse/keyboard) | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Open Dev / Diagnostics; scroll to Database (diagnostics) | DB State `NOT_INITIALIZED`, Schema `—`, Backup Count `0` | exactly that; Latest Schema Version `1.4.0`; Database File `…\local.maestro.desktop\maestro.db`; Correlation ID `cid-18ef59cc78c3dc2c-26` | PASS |
| 2 | Click `Refresh DB Status` | still `NOT_INITIALIZED`, new cid | same state, new cid; no error | PASS |
| 3 | Click `Create / Migrate` | `MIGRATED`, schema 1.4.0, applied 3, waived 1, cid | `state=MIGRATED target=MAIN schema_version=1.4.0 applied_count=3 waived_count=1 correlation_id=cid-18ef59cfb9242f80-31`; DB State `READY`; Idempotency Key `op-a9ab4da3-…` | PASS |
| 4 | File-system verification | `maestro.db` non-zero; `migrations/0001..0004.sql`; `schema_meta.schema_version = 1.4.0` | db 950272 B, schema 1.4.0, 60 tables; migrations 0001 `4c6540eb…`, 0002 `9367dbc0…`, 0003 `6907868d…`, 0004 `91d19c66…`; ledger 0001/0003/0004 applied, 0002 waived | PASS |
| 5 | Click `Refresh DB Status` | `READY`, 1.4.0 | `READY`, 1.4.0, applied 3, waived 1, new cid `cid-18ef59d399a0ff90-3e` | PASS |
| 6 | Replay unchecked; click `Create / Migrate` | `NOOP`, applied 0, version unchanged | `state=NOOP … schema_version=1.4.0 applied_count=0 waived_count=1 correlation_id=cid-18ef59d649e76e00-47`; daemon line `state=NOOP applied=0 waived=1` | PASS |
| 7 | Check `Reuse last key (replay)`; click `Create / Migrate` | `IDEMPOTENT_REPLAY`, applied 0, no new ledger row | `state=IDEMPOTENT_REPLAY … applied_count=0` cid `cid-18ef59d89221dadc-4f`; daemon line `command=db.migrate outcome=idempotent_replay … state=IDEMPOTENT_REPLAY`; UI checkbox verified checked | PASS |
| 8 | Uncheck replay; click `Backup Now` | `BACKED_UP` with backup_id/bytes/sha; file + meta on disk matching UI | `state=BACKED_UP backup_id=backup-v1_4_0-1796753576319887600 snapshot_bytes=950272 snapshot_sha256=8055806483…` cid `cid-18ef59dba8c99754-5a`; table row identical; `.db` sha `8055806483…`, `.meta` sha `336c8c62…`; Backup Count 1 | PASS |
| 9 | Check replay; click `Backup Now` | `IDEMPOTENT_REPLAY`, count unchanged, no second file | `state=IDEMPOTENT_REPLAY backup_id=backup-v1_4_0-1796753576319887600 …` cid `cid-18ef59dddfce35dc-62`; count stays 1; daemon line `outcome=idempotent_replay`; exactly 2 files on disk | PASS |
| 10 | Uncheck replay; select B1 radio; click `Restore…` | modal title `Restore database snapshot`; Backup ID=B1, Snapshot Schema Version 1.4.0, Expected Version (bound) 1.4.0, warning text, checkbox unchecked, `Confirm Restore` disabled | exact match (read-only values; dialog has no path/id input) — screenshot `S01-03-restore-dialog.png` | PASS |
| 11 | Click the disabled `Confirm Restore`, then `Cancel` | no `db.restore` request, Backup Count unchanged | 0 new `command=db.restore` lines (byte offset 32730→33310); count still 1; modal closed | PASS |
| 12 | Reopen dialog, tick `I understand this replaces the current database` | `Confirm Restore` becomes enabled | enabled (`disabled:false`); screenshot `S01-04-restored.png` taken after result | PASS |
| 13 | Click `Confirm Restore` | `RESTORED`, restored B1, pre-restore B2 created, schema 1.4.0, restored sha = B1 sha, cid | `state=RESTORED restored_backup=backup-v1_4_0-1796753576319887600 pre_restore_backup=backup-v1_4_0-1796753657087749500 schema_version=1.4.0 restored_snapshot_sha256=8055806483… correlation_id=cid-18ef59ee767c5328-94`; Backup Count 2 | PASS |
| 14 | File-system verification | B2 `.db`+`.meta` exist, mtime after click; B1 untouched; schema still 1.4.0 | B2 `5da88093…` (950272 B) + meta `adef4c48…`, created `18:14:17Z`; B1 sha unchanged; main DB schema_meta 1.4.0 | PASS |
| 15 | Log reconciliation of every UI cid | each cid exactly one `[maestro-daemon] command=<method> … correlation_id=<cid>` + one `[maestro-desktop]` echo | 9/9 checks pass (`logs/log-audit-s01.json`, `all_pass: true`); 0 redactions | PASS |
| 16 | Daemon PID cross-check | UI PID value exists, same command line | UI PID 17296; `tasklist`/CIM shows 17296 `--daemon --parent-pid 26864` | PASS |

## Expected result vs actual

Expected: empty DB created through real IPC and migrated to 1.4.0; repeated migrate and same-key replay have no side effects;
backup lands on disk with matching sha256; restore only after the second confirmation, bound to B1/1.4.0, automatic pre-restore
backup B2, and every UI correlation id reconciles with the desktop/daemon stdout.

Actual: all of the above observed and reconciled. **PASS.**

## Evidence

- Screenshots: `screenshots/S01-01-initial-db.png`, `S01-02-after-migrate.png`, `S01-02b-backup.png`,
  `S01-03-restore-dialog.png`, `S01-03b-restore-confirmed.png`, `S01-03c-restore-confirmed-final.png`, `S01-04-restored.png`
- UIA: `uia/s01-initial.json`, `uia/s01-pre-restore.json`, `uia/s01-restore-dialog.json`
- Renderer/DOM captures: `uia/cdp-s01-*.json`
- Filesystem: `scenarios/S01-after-migrate-fs.json`, `S01-after-backup1-fs.json`, `S01-after-backup-replay-fs.json`,
  `S01-after-restore-fs.json`
- Log audit: `logs/log-audit-s01.json`; logs: `logs/client-stdout.log`, `logs/client-stdout.sanitized.log`
- Process: `process/S01-final.json`

## Correlation ids used

`cid-18ef59cc78c3dc2c-26`, `cid-18ef59cfb9242f80-31`, `cid-18ef59d399a0ff90-3e`, `cid-18ef59d649e76e00-47`,
`cid-18ef59d89221dadc-4f`, `cid-18ef59dba8c99754-5a`, `cid-18ef59dddfce35dc-62`, `cid-18ef59ee767c5328-94`,
`cid-18ef59ee7a3a8fc0-95`.
