# CLIENT-TASK-I1.1-016-03 — AC-03

**Scenario id:** `CLIENT-TASK-I1.1-016-03`
**Mode:** `diagnostics_path` (backup table + `Restore database snapshot` modal)
**Acceptance ref:** AC-03
**Tested commit:** `36e7ea8709b672f01394f798d203f07ef3d4497c` (same build; after the 016-02 restart)
**Verdict: PASS**

## Preconditions (met)

- Restarted client 4340 / daemon 19436; main DB `READY` / `1.4.0`.
- Backup table contains B1 `backup-v1_4_0-1796914328192772700` (1.4.0, 950272 B,
  sha `840eec21db4e91d3de56fa30304e8dd98a15853984cb3dd1ab1bcb747233cb76`) and B2
  `backup-v1_4_0-1796914434744631200`; Backup Count N = 2.
- Log offsets captured before each mutating action; no arbitrary path/SQL/id inputs exist in the DB block.

## Safety properties verified

| # | Real UI step | Expected | Actual | Result |
| --- | --- | --- | --- | --- |
| 1 | Select B1 → `Restore…` | modal title `Restore database snapshot`, Backup ID=B1, Snapshot Schema 1.4.0, Expected Version (bound) 1.4.0 read-only, warning, unchecked box, `Confirm Restore` disabled | exact match; `screenshots/S03-01-restore-dialog.png`, `uia/cdp-s03-dialog-01.json` | PASS |
| 2 | Click disabled `Confirm Restore`, then `Cancel` | no `db.restore`, count unchanged | 0 new `command=db.restore` lines from offset 106918; count stays 2; modal closed | PASS |
| 3 | Reopen, tick `I understand this replaces the current database` | button becomes enabled | checkbox `checked:true`, `Confirm Restore disabled:false`; `screenshots/S03-02-restore-checked.png` | PASS |
| 4 | Click `Confirm Restore` | `RESTORED`, B1 restored, pre-restore B3 created, 1.4.0, restored sha = B1 sha | `state=RESTORED restored_backup=backup-v1_4_0-1796914328192772700 pre_restore_backup=backup-v1_4_0-1796914656841307200 schema_version=1.4.0 restored_snapshot_sha256=840eec21… correlation_id=cid-18efec5c23b78d28-36`; count 2→3; `screenshots/S03-03-restored.png`, `scenarios/S03-after-restore-fs.json` | PASS |
| 5 | Check `Reuse last key (replay)`, reopen dialog, tick confirm, `Confirm Restore` | `IDEMPOTENT_REPLAY`, no third backup | `state=IDEMPOTENT_REPLAY … pre_restore_backup=backup-v1_4_0-1796914656841307200 correlation_id=cid-18efec664400f63c-55`; count stays 3; daemon `outcome=idempotent_replay`; `screenshots/S03-03b-replay.png`, `scenarios/S03-after-replay-fs.json` | PASS |
| 6 | Inspect UI for arbitrary input | only list-selected backup id, no path/SQL/id field | backup selection is a radio table; modal exposes only read-only rows + confirmation checkbox | PASS |
| 7 | DB correlation-id audit | restore + replay cids each have exactly one daemon + desktop line | 2/2 checks pass (`logs/log-audit-s03.json`), 0 redactions | PASS |

`compare.py scenarios/S02-after-restart-fs.json scenarios/S03-after-replay-fs.json` reports
`tables_equal: true`, 60/60 tables, `schema_version 1.4.0/1.4.0`; B1 sha unchanged.

## Expected result vs actual

Restore fired only after the explicit second confirmation, was bound to B1/1.4.0 with a real
idempotency key, created a genuine pre-restore snapshot, kept the schema and B1 intact, and the
same-key replay created no third backup. **PASS.**

## Evidence

- Screenshots: `screenshots/S03-00-baseline.png`, `S03-01-restore-dialog.png`,
  `S03-02-restore-checked.png`, `S03-03-restored.png`, `S03-03b-replay.png`
- Renderer/DOM: `uia/cdp-s03-baseline.json`, `cdp-s03-dialog-01.json`, `cdp-s03-restored.json`,
  `cdp-s03-replay.json`
- Filesystem: `scenarios/S03-after-restore-fs.json`, `S03-after-replay-fs.json`
- Action trace: `scenarios/S03-trace.json`
- Log audit: `logs/log-audit-s03.json`
- Correlation ids: `cid-18efec5c23b78d28-36` (restore), `cid-18efec664400f63c-55` (replay)

## Scope note

This round executed the frozen AC-03 steps (confirmation gate, binding, automatic pre-restore
backup, replay, no arbitrary input). The two extra disposable-backup negative manipulations used
in the earlier round (edited `expected_version`, deleted backup id) were not part of the frozen
steps and were not repeated here.
