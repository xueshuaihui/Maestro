# TASK-I1.1-016 · G-CLIENT · Verifier round `round-20261208T175838Z`

Independent client-operation verification of **TASK-I1.1-016** (and, by approved A′, the **backfill** of
**TASK-I1.1-005**'s deferred G-CLIENT) against the **real** Maestro Desktop Client built from
`e99a76e7da604012959697d3a6122d843e81dc85` (PR #74, base `1bb58d2`, CI 6/6 green on that SHA, run `48123739418`).

Client under test: MSI sha256 `ADFF40012D3A957A699E40089E6FA6FB5A29B6F2B082A9ABC01AD57F31F164BA`,
installed exe sha256 `13B4EBCE092CB7C202A74B9FBC3B7406C996A544B1D4D06133331D42837061E8`,
UI `Build & Runtime` self-reports Commit `e99a76e7da604012959697d3a6122d843e81dc85`, Build ID `6b1845de-e99a76e`,
Contract Version **1.5.0**, Data Source `TAURI_IPC_REAL`, Mock Mode `DISABLED`.
Windows 11 `10.0.26200` x64, WebView2 `158.0.4370.61`, 1920×1200.

All operations were real hardware mouse clicks (via Win32 input injection) on real rendered controls in the installed Tauri
window (class `Tauri Window`, title `Maestro Desktop Client`); all observations were read back from the real WebView2 renderer
(DOM) and the UIA tree, plus GDI screenshots and read-only `sqlite3` file inspection. No Tauri IPC was invoked directly and no
mock was used.

## Verdicts

| Scenario | Acceptance | Verdict |
| --- | --- | --- |
| CLIENT-TASK-I1.1-016-01 | AC-01 — create / migrate / backup / restore through real IPC with correlation_id | **PASS** |
| CLIENT-TASK-I1.1-016-02 | AC-02 — injected failing migration visible, no half-usable DB | **PASS** |
| CLIENT-TASK-I1.1-016-03 | AC-03 — restore only after second confirmation, bound to backup_id / expected_version / idempotency_key, auto pre-restore backup, cid audit | **PASS** |
| CLIENT-TASK-I1.1-005-01 | TASK-I1.1-005/AC-01 — empty DB create / migrate / backup / restore (fresh profile) | **PASS** |
| CLIENT-TASK-I1.1-005-02 | TASK-I1.1-005/AC-02 — injected failure leaves client not half-usable | **PASS** |

**backfill_head_sha** for the two 005 scenarios = `e99a76e7da604012959697d3a6122d843e81dc85` (measured on the 016 head, not
copied from 005).

## Headline evidence

1. **016-01** — fresh profile `NOT_INITIALIZED` → `Create / Migrate` gave
   `state=MIGRATED target=MAIN schema_version=1.4.0 applied_count=3 waived_count=1 correlation_id=cid-18ef59cfb9242f80-31`;
   `maestro.db` 950272 B with `schema_meta.schema_version=1.4.0`, 60 tables and the four migration files on disk.
   A second migrate was `NOOP applied_count=0`; the same-key replay was `IDEMPOTENT_REPLAY` with no new ledger row.
   `Backup Now` produced `backup-v1_4_0-1796753576319887600` (950272 B, sha256 `8055806483…`) with matching `.db`/`.meta`
   files on disk; the same-key backup replay was `IDEMPOTENT_REPLAY` with the count unchanged.
   The restore dialog bound B1 / 1.4.0, `Confirm Restore` was disabled until the confirmation checkbox was ticked, a click on
   the disabled button produced **0** `db.restore` requests, and the confirmed restore returned
   `state=RESTORED … pre_restore_backup=backup-v1_4_0-1796753657087749500 … correlation_id=cid-18ef59ee767c5328-94`.
2. **016-02** — `Inject Failing Migration` armed the block without any `db.migrate` IPC; `Run Injected Migrate` returned
   `state=FAILED target=INJECTION_SCRATCH error_code=DB_MIGRATION_FAILED … syntax error … correlation_id=cid-18ef59fbdd8b1290-bc`.
   The scratch DB is a 4096-byte SQLite file with **0 tables**/no `schema_meta` and a real `.unstartable` marker containing
   `code=DB_MIGRATION_FAILED`; the main DB stayed `READY`/`1.4.0` with the same 60 tables, including after a real client
   restart (screenshot `S02-03-after-restart.png`).
3. **016-03** — each safety property exercised separately through the real dialog: disabled/no-confirm click → no IPC and no
   backup count change; wrong bound `expected_version` (disposable `.meta` edited 1.4.0→1.3.0 after the dialog opened) →
   `DB_RESTORE_VERSION_MISMATCH` with zero side effects; missing backup id (disposable backup files deleted after the dialog
   opened) → `DB_BACKUP_NOT_FOUND` with zero side effects; correct bindings → `RESTORED` with automatic pre-restore
   `backup-v1_4_0-1796753868594261900` (count 2→3, B1 sha unchanged); same-key replay → `IDEMPOTENT_REPLAY`, count stays 3,
   daemon log `outcome=idempotent_replay`. The DB is back to `READY`/1.4.0/60 tables.
4. **005-01** — fresh profile (previous artifacts archived with a hash manifest): `MIGRATED 1.4.0 / applied 3 / waived 1`,
   cid `cid-18ef5a427090e164-15`; backup `backup-v1_4_0-1796754029827246300` opened **independently** read-only (60 tables,
   `schema_meta=1.4.0`); repeated migrate `NOOP applied_count=0`; UI daemon PID 21552 = real `tasklist` PID.
5. **005-02** — scratch injection failed with `DB_MIGRATION_FAILED` cid `cid-18ef5a4cc0dff8e4-39`; main DB 60 tables /
   1.4.0 unchanged; after restart main still 1.4.0/60 tables and the injection DB still `UNSTARTABLE` with its marker.
6. **Correlation ids** — every UI-visible cid reconciles verbatim with exactly one `[maestro-daemon]` audit line (expected
   outcome) and one `[maestro-desktop]` echo: 9/9 (016-01), 1/1 (016-02), 5/5 (016-03), 4/4 (005). Sanitized log: 899 lines,
   0 redactions, no token/secret/api-key match. Replay lines correctly show `outcome=idempotent_replay` on the daemon line and
   `outcome=ok` on the desktop line (desktop logs transport success; this is asserted separately in the audits).
7. No `probe_protocol_error` or unexpected exception was observed in the client stdout.

## Restart-behaviour deviation (must be read by the gate owner)

After every graceful client close, `daemon.json` is `stopped: true`; a relaunched client shows
`DISCONNECTED (shutdown_completed)` and the DB block stays `—` until the operator uses the in-app
`Start / Reconnect Daemon` control (and then `Refresh DB Status`). The frozen 016-02 / 005-02 restart steps say only “relaunch
and record the main DB state”. The verifier used the sanctioned in-app controls and then executed the DB assertions
(main `READY`/1.4.0, injection `UNSTARTABLE`), judging the frozen safety property “does not come up half-usable”.
016 explicitly excludes 003/017 supervisor semantics. **If the gate owner reads the restart step as requiring automatic daemon
startup, these two scenarios must be reclassified as FAIL on this SHA** — the observed behaviour is recorded verbatim in
`run-metadata.json` (`verifier_deviations`, `known_observations`) and in both scenario reports.

Secondary observation for G-CR: while the daemon is unreachable the Daemon Health block shows `DB State NOT_CONFIGURED`, a
client-side synthetic value in `src-tauri/desktop/src/client.rs`; the daemon's own probe values (`NOT_INITIALIZED` / `READY` /
`UNSTARTABLE`) were all observed correctly. This is not a failure of any frozen DB scenario but may matter to WP-B's
“delete the NOT_CONFIGURED hardcode” requirement.

## Files

```
run-metadata.json                       round identity, build/install facts, sessions, per-scenario evidence, backfill block
SUMMARY.md
SCENARIO-01-AC01.md  SCENARIO-02-AC02.md  SCENARIO-03-AC03.md
SCENARIO-005-01-AC01.md  SCENARIO-005-02-AC02.md
logs/client-stdout.log                  raw captured stdout (client + daemon audit lines)
logs/client-stdout.sanitized.log        899 lines, 0 redactions
logs/log-audit-s01.json s02 s03 s005    cid ↔ daemon/desktop reconciliation (all_pass true)
logs/close-sessions.md                  all four real close-button sessions (PIDs/timestamps)
logs/final-file-manifest.json           final maestro.db / backups / migrations / diagnostics hashes
logs/environment.json                   OS / CPU / WebView2 / screen / timezone
logs/tauri-build.log logs/msi-install.log logs/pnpm-install.log
uia/                                    raw UIA dumps + renderer DOM (CDP) captures (cdp-*.json)
screenshots/                            S01-… (016-01), S02-… (016-02), S03-… (016-03), B01-…/B02-… (005 backfill)
scenarios/                              per-step DOM state, read-only SQLite probes, audit specs
process/                                Win32_Process CIM snapshots, final close-session.json
archive/after-016-20261208T1819Z/       pre-backfill DB/backup artifacts (16 files) + hash manifest
archive/after-005-backfill-20261208T1822Z/ post-round copy of the fresh-profile artifacts
scripts/                                verifier scripts used for this round (see Provenance)
```

## Provenance of scripts

Copied unchanged from `TASK-I1.1-015/evidence/verifier/round-20261208T140420Z/scripts/`: `launch.cmd` (log path updated for
this round), `uia_dump.py`, `shotpy.py`, `winctrl.py`, `close_client.py`, `log_audit.py`, `proc_snapshot.py`, `health_read.py`,
`cdp-eval.ps1`, `act.py`. New for this round: `dbread.py`, `vlib.py`, `dbstate.js`, `act2.py`, `fscheck.py`, `probe_sqlite.py`,
`showjson.py`, `uia_names.py`, `audit.py`, `logread.py`, `compare.py`, `forward.cmd`.

## Cleanup / final state

All four client sessions were ended with real close-button clicks; the final process check returned **no**
`maestro-desktop.exe` and no app WebView2 children (`logs/close-sessions.md`). PIDs terminated by the app's own graceful close:
26864/17296, 14508/14412, 25152/21552, 5700/4176. Nothing was uninstalled; nothing was committed. A Tauri build side effect
(regenerated `permissions/autogenerated/*.toml`) was reverted with `git checkout -- src-tauri/desktop/permissions/autogenerated/`;
the worktree has no source diff, only the untracked evidence directory.

Final live artifacts: `maestro.db` sha256 `330dcdf5dd8b27ef5b43684860b5bb4c90691ce54221feac5bd0c846ba7dc1a3`
(schema 1.4.0, 60 tables); injection `failure-injection.db` + `.unstartable` marker preserved in the profile and copied to
`archive/after-005-backfill-20261208T1822Z`.

macOS was **not tested** (no host/runner); the platform scope exercised is Windows 10/11 x64 + WebView2 as frozen.
