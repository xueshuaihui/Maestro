# Registered upstream defects (outside TASK-I1.1-016 scope)

These defects were found while reviewing TASK-I1.1-016's use of
`TASK-I1.1-005`'s SQLite infrastructure. They live under
`src-tauri/crates/**`, which the 016 card explicitly forbids changing, so 016
registers them and does not claim to fix them.

## DEF-I1.1-005-001 — 005 restore can return before its rollback branch

- **Location:** `src-tauri/crates/maestro-infrastructure/src/sqlite/backup.rs:405-412`.
- **Defect:** in `BackupStore::restore`, the live database copy is performed with
  `copy_snapshot_into(db, &record.snapshot_path)` followed by
  `remove_snapshot_sidecars(...)`, `copied?`, and `let observed =
  db.schema_version()?;`. If the copy fails part-way (I/O error, closed source,
  etc.) or `schema_version()` errors, the function returns **before** the
  post-check rollback branch, so the live database may have been partially
  overwritten and is not rolled back or marked unstartable by 005. 005 only
  rolls back the post-check *version mismatch* case (`:412-459`).
- **Impact on 016:** the 016 command layer returns `DB_RESTORE_FAILED` and writes
  a failure idempotency row, but it cannot repair the live file. 016 therefore
  makes **no claim** that the restore window is closed; its guarantees are the
  command-layer ones (server-side `confirm`, `BackupId` validation, binding
  `expected_version` before replacement, asserted pre-restore snapshot, audit).
- **Status:** registered upstream, out of TASK-I1.1-016 scope.
- **Required follow-up:** a 005 fix that rolls back (or fail-closed marks the
  database unstartable) on a mid-copy/`schema_version` error, plus a 005 test
  that injects a mid-copy failure and asserts rollback or the unstartable
  marker.
