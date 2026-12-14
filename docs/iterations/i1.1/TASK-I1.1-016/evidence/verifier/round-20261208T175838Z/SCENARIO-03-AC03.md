# CLIENT-TASK-I1.1-016-03 — AC-03

**Scenario id:** `CLIENT-TASK-I1.1-016-03`
**Mode:** `diagnostics_path` (real Tauri client → Dev / Diagnostics → backup table + `Restore database snapshot` dialog)
**Acceptance ref:** AC-03
**Tested commit:** `e99a76e7da604012959697d3a6122d843e81dc85` (same client/build; scenario ran after the scenario-02 restart)
**Verdict: PASS**

## Preconditions (met)

- Same client (PID 14508) / daemon (PID 14412) after the scenario-02 restart; main DB `READY` / `1.4.0`.
- Backup table already contains B1 = `backup-v1_4_0-1796753576319887600` (1.4.0, 950272 B,
  sha256 `8055806483ebc4b3c5da1af4f7aa81c5850a903677826edfb7342e5ef22ebf98`).
- Backup Count N = 2 before the restore; log offset recorded before each mutating action.

## Safety properties verified separately

| # | Property | Step | Expected | Actual | Result |
| --- | --- | --- | --- | --- | --- |
| 1 | Restore refused without the explicit second confirmation | Select B1 → `Restore…`; dialog shows Backup ID / Snapshot Schema Version 1.4.0 / Expected Version (bound) 1.4.0 (read-only), warning, unchecked box; `Confirm Restore` disabled. Click the disabled button. | no IPC; count unchanged | dialog exactly as frozen; disabled click produced **0** new `command=db.restore` lines (offset 72231→72809) and Backup Count stayed 2; `Cancel` closed the dialog | PASS |
| 2 | Restore refused with a wrong `expected_version` | Created disposable Bx = `backup-v1_4_0-1796753904995852300`; opened the dialog bound to 1.4.0; then edited Bx `.meta` `schema_version=1.4.0 → 1.3.0` (sha256 `2E84FBE2… → 53FDCB25…`); ticked the box and clicked `Confirm Restore` | stable refusal, zero side effects | UI: `state=FAILED error_code=DB_RESTORE_VERSION_MISMATCH message=snapshot backup-v1_4_0-1796753904995852300 holds schema version Some("1.3.0"), caller expects 1.4.0 retryable=false correlation_id=cid-18ef5a2e168258ec-70`; no new pre-restore backup (count still 4); main DB unchanged. Meta restored afterwards (sha back to `2E84FBE2…`) and `Refresh DB Status` shows Bx 1.4.0 again | PASS |
| 3 | Restore refused for a missing backup id | Selected Bx again, opened the dialog bound to 1.4.0, then deleted Bx `.db` (sha `C2661A59…`) and `.meta` externally; clicked `Confirm Restore` | stable refusal, no half-created backup | UI: `state=FAILED error_code=DB_BACKUP_NOT_FOUND message=no snapshot backup-v1_4_0-1796753904995852300 in …\backups retryable=false correlation_id=cid-18ef5a33e844455c-84`; Backup Count dropped to 3 after refresh; main DB `READY`/1.4.0/60 tables | PASS |
| 4 | Successful restore when bindings are correct, with a pre-restore safety backup | Tick the confirm box (button enabled) → `Confirm Restore` | `RESTORED`, B1 restored, new pre-restore B2 created, schema 1.4.0, restored sha = B1 sha | `state=RESTORED restored_backup=backup-v1_4_0-1796753576319887600 pre_restore_backup=backup-v1_4_0-1796753868594261900 schema_version=1.4.0 restored_snapshot_sha256=8055806483… correlation_id=cid-18ef5a1fb52b0318-40`; Backup Count 2 → 3; B2 `.db`/`.meta` on disk dated `18:17:48Z`; B1 file sha unchanged; main `schema_meta.schema_version=1.4.0` | PASS |
| 5 | Same `idempotency_key` replay produces no second side effect | Check `Reuse last key (replay)`; reopen dialog, tick confirm, `Confirm Restore` | `IDEMPOTENT_REPLAY`; no new backup | `state=IDEMPOTENT_REPLAY restored_backup=backup-v1_4_0-1796753576319887600 pre_restore_backup=backup-v1_4_0-1796753868594261900 … correlation_id=cid-18ef5a24323a3820-4f`; Backup Count stays 3; daemon log `command=db.restore outcome=idempotent_replay … backup_id=… expected_version=1.4.0 pre_restore_backup_id=…` | PASS |
| 6 | No arbitrary path / arbitrary SQL / arbitrary id in the UI | Inspect the DB block and dialog | only list-selected `backup_id`; no text inputs | dialog exposes only read-only Backup ID / Snapshot Schema Version / Expected Version (bound) + checkbox; backup selection is a radio in the table; no path/SQL input anywhere in the DB block | PASS |

Frozen steps not repeated above (recorded in the captures): the dialog screenshot before confirmation, the cancel path, and the
`Confirm Restore` disabled→enabled transition were all observed with real mouse clicks (`S03-01`, `S03-02`).

## Expected result vs actual

Expected: restore fires only after an explicit second confirmation; the request is bound to B1 / expected 1.4.0 /
idempotency_key; 005 creates the pre-restore snapshot B2; after success the version is still 1.4.0, B1 is intact and B2 is on
disk; UI/desktop/daemon correlation ids match; a same-key replay creates no second backup. Additionally (orchestrator-required):
wrong expected_version and missing backup id are refused with stable codes and zero side effects.

Actual: every item above observed. **PASS.**

## Evidence

- Screenshots: `screenshots/S03-00-baseline.png`, `S03-01-restore-dialog.png`, `S03-02-restore-checked.png`,
  `S03-03-restored.png`, `S03-03b-replay.png`, `S03-04-wrong-version.png`, `S03-05-missing-backup.png`
- DOM/UIA: `uia/cdp-s03-baseline.json`, `cdp-s03-dialog-01.json`, `cdp-s03-restored.json`, `cdp-s03-replay.json`,
  `cdp-s03-wrongver-result.json`, `cdp-s03-missing-result.json`
- Filesystem: `scenarios/S03-after-replay-fs.json`, `scenarios/S03-after-missing-fs.json`
- Log audit: `logs/log-audit-s03.json` (5/5 checks pass, 0 redactions)
- DB invariance: `scripts/compare.py scenarios/S02-baseline-fs.json scenarios/S03-after-missing-fs.json` →
  `tables_equal: true, table_count 60/60, schema_version 1.4.0/1.4.0`

## Correlation ids used

`cid-18ef5a1fb52b0318-40` (restore ok), `cid-18ef5a24323a3820-4f` (replay), `cid-18ef5a282f6cc3d4-5c` (disposable backup),
`cid-18ef5a2e168258ec-70` (version mismatch), `cid-18ef5a33e844455c-84` (missing backup).

## Notes

The negative paths used deliberate, recorded external file manipulation of a **disposable** backup (metadata edit / file
deletion) so that a server-side refusal could be exercised through the real dialog. B1 and the live DB were never modified by
those manipulations; the disposable `Bx` was destroyed on purpose and removed from the table by the following status refresh.
