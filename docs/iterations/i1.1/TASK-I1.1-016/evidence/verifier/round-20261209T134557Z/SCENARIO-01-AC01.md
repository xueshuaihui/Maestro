# CLIENT-TASK-I1.1-016-01 — AC-01

**Scenario id:** `CLIENT-TASK-I1.1-016-01`
**Mode:** `diagnostics_path` (real Tauri client → Dev / Diagnostics → Database (diagnostics))
**Acceptance ref:** AC-01
**Tested commit:** `36e7ea8709b672f01394f798d203f07ef3d4497c`
**Client build:** UI Build & Runtime reports Commit `36e7ea8709b672f01394f798d203f07ef3d4497c`,
Build ID `6b1ab5d1-36e7ea8`, Contract Version `1.5.0`, App `maestro-desktop` `0.1.0`,
Data Source `TAURI_IPC_REAL`, Mock Mode `DISABLED`.
**Verdict: PASS**

## Preconditions (met)

| Precondition | Evidence |
| --- | --- |
| Head SHA = `36e7ea8…`; installed MSI from that build | `run-metadata.json` → build/install; `uia/cdp-launch-health.json` |
| Windows 11 10.0.26200 x64 + WebView2 158.0.4370.61 | `logs/environment.json` |
| Fresh profile: no `maestro.db`, `backups/`, `migrations/`, `diagnostics/` | `archive/PRE-PROFILE-STATE.json`; `scenarios/S01-before-migrate-fs.json` |
| Real window/renderer/UIA | `logs/host-launch-history.md`; renderer PID 3888; class `Tauri Window`; title `Maestro Desktop Client`; `uia/launch-health-navigated.json` = 351 nodes / 229 text items |
| Daemon reachable | instance `inst-3f9c-ce742e1ac77d0d20`, PID 16284, parent 12092 |

The verbatim `launch.cmd`/`forward.cmd` attempts at 14:43:27Z and 14:45:10Z produced no app
process/renderer on this host; the same `cmd start` → `explorer.exe` → `.cmd` channel with a marked
wrapper produced a healthy renderer at 14:47:25Z. This is a host-launch failure, not a product
failure (`logs/host-launch-history.md`). A stale stopped daemon required the in-app
`Start / Reconnect Daemon` control before the first DB status; recorded as an observation.

## Steps, expected vs actual

| # | Real UI step | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Dev / Diagnostics → Database block; capture initial | `NOT_INITIALIZED`, Schema `—`, count 0 | exactly that; Latest `1.4.0`, Unstartable `no`; `screenshots/S01-01-initial-db.png` | PASS |
| 2 | Click `Refresh DB Status` | still `NOT_INITIALIZED`, new UI cid | same state, UI poll cid `cid-18efebf4f8160904-60` | PASS |
| 3 | Click `Create / Migrate` | `MIGRATED`, 1.4.0, applied 3, waived 1, cid | `state=MIGRATED target=MAIN schema_version=1.4.0 applied_count=3 waived_count=1 correlation_id=cid-18efebf5c3e35c80-63`; screenshot `S01-02-after-migrate.png` | PASS |
| 4 | File-system/sqlite check | db + four migrations, schema 1.4.0 | `maestro.db` 950272 B, 60 tables, four migration files with recorded sha256; `scenarios/S01-after-migrate-fs.json` | PASS |
| 5 | Click `Refresh DB Status` | `READY`, 1.4.0 | exactly that; UI poll cid `cid-18efebfdcbcc41ac-7c` | PASS |
| 6 | Unchecked replay → `Create / Migrate` | `NOOP`, applied 0 | `cid-18efebfe98909e2c-7f`, `state=NOOP applied_count=0` | PASS |
| 7 | Checked replay → `Create / Migrate` | `IDEMPOTENT_REPLAY` | `cid-18efec0720c514dc-9a`; daemon line `outcome=idempotent_replay`; `uia/cdp-s01-migrate-replay.json` | PASS |
| 8 | Unchecked → `Backup Now` | B1 with matching sha, count 1 | `backup-v1_4_0-1796914328192772700`, 950272 B, sha `840eec21db4e91d…`, cid `cid-18efec0f9ef36270-b4`; `.db`/`.meta` on disk; screenshot `S01-02b-backup.png` | PASS |
| 9 | Checked replay → `Backup Now` | no second backup | `cid-18efec1b48003504-d8`, `IDEMPOTENT_REPLAY`, count stays 1; `scenarios/S01-after-backup-replay-fs.json` | PASS |
| 10 | Select B1 → `Restore…`; click disabled `Confirm Restore`; `Cancel` | dialog bound to B1/1.4.0, disabled button sends no IPC | dialog rows exact, checkbox unchecked, button disabled; 0 new `command=db.restore` lines from offset 65920; count stays 1 | PASS |
| 11 | Reopen, tick confirmation, click `Confirm Restore` | `RESTORED`, auto pre-restore B2, B1 unchanged | `cid-18efec286d1f2270-ff`, `pre_restore_backup=backup-v1_4_0-1796914434744631200`, restored sha = B1 sha, count 2; `scenarios/S01-after-restore-fs.json`; screenshot `S01-04-restored.png` | PASS |
| 12 | DB correlation-id audit | each DB cid exactly one daemon + desktop line | 6/6 checks pass (`logs/log-audit-s01.json`); 0 redactions | PASS |
| 13 | Daemon PID cross-check | UI PID = real process | UI PID 16284 = `tasklist`/CIM; `process/B01-tasklist.json` pattern shows the same command-line convention | PASS |

## Expected result vs actual

All frozen AC-01 properties were observed through the real client: fresh creation/migration, real
SQLite and migration files, idempotent migrate and backup, confirmation-gated restore with an
automatic pre-restore snapshot, and verbatim cid reconciliation. **PASS.**

## Evidence

- Screenshots: `screenshots/S01-01-initial-db.png`, `S01-02-after-migrate.png`, `S01-02b-backup.png`,
  `S01-03-restore-dialog.png`, `S01-03b-restore-checked.png`, `S01-04-restored.png`
- Renderer/DOM: `uia/cdp-s01-initial.json`, `cdp-s01-refresh.json`, `cdp-s01-migrate.json`,
  `cdp-s01-noop.json`, `cdp-s01-migrate-replay.json`, `cdp-s01-backup.json`,
  `cdp-s01-backup-replay.json`, `cdp-s01-restored.json`; UIA `uia/s01-initial.json`
- Filesystem: `scenarios/S01-before-migrate-fs.json`, `S01-after-migrate-fs.json`,
  `S01-after-backup1-fs.json`, `S01-after-backup-replay-fs.json`, `S01-after-restore-fs.json`
- Action trace: `scenarios/S01-part-b-trace.json` (steps 1–9 are reconstructed from the timestamped `uia/cdp-s01-*.json` captures)
- Log audit: `logs/log-audit-s01.json`; raw/sanitized stdout `logs/client-stdout.log`,
  `logs/client-stdout.sanitized.log`

## Correlation ids used (DB commands)

`cid-18efebf5c3e35c80-63` (migrate), `cid-18efebfe98909e2c-7f` (NOOP migrate),
`cid-18efec0720c514dc-9a` (migrate replay), `cid-18efec0f9ef36270-b4` (backup),
`cid-18efec1b48003504-d8` (backup replay), `cid-18efec286d1f2270-ff` (restore).
UI `Refresh DB Status` poll cids are client-local status polls and have no daemon audit line;
they are not included in the DB-command audit.
