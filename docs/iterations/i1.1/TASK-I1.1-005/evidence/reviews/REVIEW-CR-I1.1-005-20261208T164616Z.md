# REVIEW-CR-I1.1-005 — Independent Code Review

| Field | Value |
|---|---|
| review_id | `CR-I1.1-005-20261208T164616Z` |
| reviewed_head_sha | `a572853fff0386807d83e23357908effd1a1f701` |
| base_sha | `4f71f575547d52c3556e8cc2eca28f527d1d92ff` (`main`, = merge-base) |
| task_id | `TASK-I1.1-005` |
| pr | https://github.com/xueshuaihui/Maestro/pull/70 |
| role | Independent Code Reviewer (did not author, did not modify) |
| worktree | `C:/Users/xuesh/.maestro/worktrees/maestro-impl-005` (HEAD == reviewed SHA, clean) |
| review_time_utc | `2026-12-08T16:46:16Z` |
| **decision** | **CHANGES_REQUESTED** |

## 1. Verdict summary

| Severity | Count |
|---|---|
| BLOCKER | 1 |
| MAJOR | 3 |
| MINOR | 5 |
| NIT | 4 |

The SQLite execution layer is genuinely real‑file, single‑transaction‑per‑migration, and the
dependency/licence change is materially correct (21 pinned crates all MIT/Apache‑2.0, `tempfile`
gone, guard passes). But the **fail‑closed AC‑02 path is broken on Windows** (the documented
primary test OS): the fresh‑database recovery deletes an *open* SQLite file, which the bundled
Windows VFS refuses; the half‑migrated DB survives, and nothing ever reads the `*.unstartable`
marker, so the next start can use it. The test that claims to cover this
(`a_failing_migration_leaves_nothing_behind`) passes anyway because it asserts only the error
string and the marker file, not the database state. Combined with the missing populated‑DB
auto‑restore test and the untested failing self‑transacting migration, AC‑02 is not evidenced.

## 2. Scope discipline — PASS

`git diff --name-status 4f71f57...a572853` returns exactly 16 paths. All are inside the card /
PCR‑002 write scopes. **`docs/tasks/tasks.yaml` has zero diff vs `main`** (DOC‑045 §17 satisfied;
`git diff main -- docs/tasks/tasks.yaml` is empty).

| # | File | In approved scope? | Verdict |
|---|---|---|---|
| 1 | `docs/09_持久化数据模型.md` | `docs/` | PASS (correction is accurate) |
| 2 | `docs/FILE_INDEX.txt` | `docs/` | PASS (254/254/254, sets equal) |
| 3 | `docs/SHA256SUMS.txt` | `docs/` | PASS (all sampled hashes match git blobs) |
| 4 | `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256` | `docs/` | PASS (matches HEAD lock blob) |
| 5 | `docs/iterations/i1.1/TASK-I1.1-005/TASK-EXECUTION-PLAN.yaml` | `docs/` | PASS (hash re-frozen to `e245b3…`, verified) |
| 6 | `docs/iterations/i1.1/TASK-I1.1-005/evidence/baseline/BASELINE-VALIDATION-20261209T002404Z.md` | `docs/` (WP‑001; evidence/ is WP‑002's dir) | PASS, see CR-005-013 |
| 7 | `scripts/check_licenses.py` | PCR‑002 scope | PASS scope, **CR-005-004 logic gap** |
| 8 | `src-tauri/Cargo.lock` | card | PASS (exactly +21 packages; no removals) |
| 9 | `src-tauri/Cargo.toml` | card | PASS scope, **CR-005-007 citation** |
| 10 | `src-tauri/crates/maestro-infrastructure/Cargo.toml` | card | PASS scope, CR-005-010 comment |
| 11 | `src-tauri/crates/maestro-infrastructure/src/lib.rs` | card | PASS (`pub mod sqlite;`) |
| 12 | `…/src/sqlite/backup.rs` | card | PASS scope, findings below |
| 13 | `…/src/sqlite/connection.rs` | card | PASS scope, findings below |
| 14 | `…/src/sqlite/migrations.rs` | card | PASS scope, findings below |
| 15 | `…/src/sqlite/mod.rs` | card | PASS scope, findings below |
| 16 | `…/src/sqlite/test_support.rs` | card | PASS (test-only helper) |

Out‑of‑scope diff: **none**. No changes to `contracts/`, `migrations/`, `tests/`, desktop or
front‑end. The runner takes the migration directory as a parameter (`migrations.rs:337`), so the
crate‑local TC‑035 fixture directory is not hard‑coded — WP‑001 `non_goals` honoured.

## 3. Findings

### CR-005-001 — BLOCKER — fresh‑DB failure recovery cannot discard the database on Windows

`migrations.rs:614-628`:

```rust
fn recover(&self, pre_migration_backup: Option<&BackupRecord>) -> String {
    match pre_migration_backup {
        None => {
            // ... The partially written file is useless; removing it is the only way
            // the next start sees a clean slate rather than a half schema.
            match std::fs::remove_file(self.db.path()) {
```

`self.db` is alive when `recover` runs (the runner borrows it; see `migrations.rs:336-343`,
`migrate(&self, …)`), so the SQLite connection holds the main database file open. The bundled
Windows VFS in `libsqlite3-sys 0.40.0` opens the main DB without delete sharing:

```
C:\Users\xuesh\.cargo\registry\src\rsproxy.cn-e3de039b2554c837\libsqlite3-sys-0.40.0\sqlite3\sqlite3.c
  if( 0==sqlite3_uri_boolean(zName, "exclusive", 0) ){
    dwShareMode = FILE_SHARE_READ | FILE_SHARE_WRITE;
```

I reproduced the consequence on this Windows host with the same SQLite Windows VFS
(`sqlite3.connect(path); PRAGMA journal_mode=WAL; INSERT; keep connection open; os.remove(path)`):

```
os.remove(main db) while connection open: FAILED: [WinError 32] ... 文件正由另一进程使用
```

So on Windows `recover(None)` always lands in the `Err(error)` arm and reports
`could not discard fresh database: …`. The partially migrated `maestro.db` (e.g. 0001 committed,
0003 rolled back, therefore `schema_meta=1.2.0` with user tables) **remains on disk**. That
contradicts the frozen output contract
`TASK-EXECUTION-PLAN.yaml:70`: “注入必然失败的迁移后，库文件的 schema version 与表集合保持不变”.

The covering test cannot see it. `migrations.rs:1046-1074` asserts only:

```rust
assert_eq!(err.code(), DbErrorCode::MigrationFailed);
assert!(err.message().contains("recovery:"));   // always true: the format string adds it
assert!(db.is_marked_unstartable());
```

It never re-opens the DB, never asserts `db.table_names().is_empty()` / `schema_version() == None`,
and never checks that the discard succeeded. `err.message().contains("recovery:")` is true even
when recovery failed, so the test passes on both Unix and Windows regardless of whether the file
was removed. (It also leaves `-wal`/`-shm` unaddressed on the Unix path.)

**Required:** make the discard actually work — drop/close the live connection before deleting (and
delete `-wal`/`-shm` too), or restore into a fresh file and atomically replace; then add a test
that asserts the post‑failure state (no user tables / no DB file / marker), not just the string.

### CR-005-002 — MAJOR — the “unstartable” marker is written but never enforced

`connection.rs:278-281`:

```rust
/// Whether a previous run left the database marked unstartable.
pub fn is_marked_unstartable(&self) -> bool {
    self.unstartable_marker().exists()
}
```

`migrations.rs:449` writes the marker and `migrations.rs:436`/`638` clear it, but a repo‑wide
grep shows **no production caller** of `is_marked_unstartable()` — only asserts in tests
(`migrations.rs:869,988,1071`; `connection.rs:474,477,481`). `Db::open` (`connection.rs:59-88`)
does not consult it and happily opens a marked database; `migrate` does not check it either. So
after a failed recovery (CR-005-001 on Windows, or any restore failure at
`migrations.rs:645-647`) the next start can open and use the DB that the plan says must not be
started (`TASK-EXECUTION-PLAN.yaml:36` “不允许带病启动”). `DbErrorCode::Unstartable` is declared
“must be restored from a snapshot” (`mod.rs:72-73`) but has no producer on the open path.

**Required:** either make `Db::open` (or an explicit checked‑open API) refuse a marked DB with
`DB_UNSTARTABLE`, or explicitly document that TASK-I1.1-016 owns this enforcement and pin it with
a contract/test seam; either way this PR’s comments must not imply the marker is already effective.

### CR-005-003 — MAJOR — AC-02 tests do not verify “no half‑usable state”

The frozen output contract (`TASK-EXECUTION-PLAN.yaml:69-71`) requires, after an injected failing
migration: (a) real execution of all four root migrations, (b) schema version and table set
**unchanged**, (c) explicit unstartable marker. Only (c) is asserted.

Gaps:
1. `migrations.rs:1046-1074` — only error code + message + marker (see CR-005-001).
2. No test injects a failing migration into a **populated** DB and asserts the pre‑migration
   snapshot is auto‑restored by `recover()` (`migrations.rs:629-650`). The only restore tests are
   manual (`backup.rs:636-665`, `migrations.rs:1103-1136`) and never exercise the failure path.
3. The failing script in `a_failing_migration_leaves_nothing_behind` is
   `"CREATE TABLE broken (id INTEGER PRIMARY KEY;\n"` (`migrations.rs:1059-1063`) — **no
   `BEGIN`/`COMMIT`** — so the self‑transacting failure branch (`migrations.rs:535-558`, the code
   that must `ROLLBACK` a script‑opened transaction) is never executed. Both script styles are
   tested for *success* (`migrations.rs:853-859`) but only the wrapped style for failure.
4. `a_wrong_expected_version_fails_the_post_check` (`migrations.rs:980-989`) likewise asserts only
   the marker; on Unix the fresh DB is deleted, on Windows it is not — the test is OS‑blind.

**Required:** add the populated‑DB failing‑migration test (assert version/table set restored and
marker cleared), a failing self‑transacting script test (assert rollback leaves no partial object),
and make the fresh‑DB test assert the actual post‑condition.

### CR-005-004 — MAJOR — `check_licenses.py` fails open on duplicate crate versions (demonstrated)

`scripts/check_licenses.py:94-105` collapses packages into a `name → version` dict:

```python
third_party: dict[str, str] = {}
...
    if re.search(r"^source = ", block, re.MULTILINE):
        third_party[name] = version
```

Cargo.lock legitimately contains multiple versions of the same crate. If two blocks share a name,
the last block wins. I demonstrated the bypass against the real module (scratch copy of the lock,
no worktree change): inject `${crate}@9.9.9` **before** the pinned block and the guard reports:

```
third_party count reported: 21
sha2 reported version: 0.10.9
problems: NONE -> the duplicate 9.9.9 block slipped through
```

So an unreviewed duplicate version can ship while `check_licenses.py` still prints
`PASS (Rust: 7 local members, 21 pinned third-party; …)`. This contradicts the claim in
`check_licenses.py:11-13` (“an added, removed or re-versioned crate — including a transitive
one — fails here”) and PCR‑002 §3 (“任何新增、删除或改版……都会让 CI 变红”).

The current lock is clean (21 packages, no duplicate names), so nothing is wrong *today*; the
guard’s contract is what fails open.

**Required:** collect `set[(name, version)]` (and reject a duplicate name with differing versions
explicitly), and add a negative test. Also see MINOR‑1.

### CR-005-005 — MINOR — rollback errors are swallowed, contradicting an explicit doc claim

`mod.rs:100-101`:

```rust
/// and every call site needs to attach its own context. Nothing here ever
/// swallows an underlying `rusqlite` error — it is always carried in `message`.
```

But `migrations.rs:520` does `let _ = transaction.rollback();` and `migrations.rs:547-556` does
`let _ = self.db.with(|connection| { … ROLLBACK … });` — the rollback result is discarded on both
failure paths. If the rollback fails, the connection can be left in an open transaction; that
failure then disappears from the returned error and from recovery. This is exactly the
“comment says X, code does Y” class the review brief asks to catch.

**Required:** propagate/attach the rollback failure to the returned `DbError` (or correct the doc
claim if best‑effort rollback is intentional).

### CR-005-006 — MINOR — restore post‑check failure leaves the live DB replaced (not atomic on that path)

`backup.rs:412-422`:

```rust
let observed = db.schema_version()?;
if observed != record.metadata.schema_version {
    return Err(DbError::new(
        DbErrorCode::RestoreFailed,
        format!("after restoring {id} the schema version is {observed:?}, expected {:?}; a safety snapshot was kept as {}", …),
    ));
}
```

The comment at `backup.rs:362-367` says “A restore that cannot prove its target version never
touches the database”, but the *post*-check runs after the online copy has already overwritten the
destination. If the snapshot’s metadata version disagrees with its content (tampered metadata with
a matching new `snapshot_sha256`), the caller gets `Err` while the live DB is left at the
unexpected version; the `pre_restore` snapshot is reported but not automatically re-applied. This
is a narrow corruption case, but the error path mutates a live DB and returns failure.

**Required:** on post‑check mismatch, restore `pre_restore` before returning, or reword the doc so
it does not claim the DB is untouched.

### CR-005-007 — MINOR — D‑K7 comment cites the wrong PCR

`src-tauri/Cargo.toml:22`:

```
# TASK-I1.1-005 (PCR-I1.1-005-001), which delivers the real SQLite execution
```

The dependency‑policy change was approved by **PCR-I1.1-005-002**
(`PCR-002-dependency-policy-d-k7-pinned.md`); PCR‑001 is the A′ 005/016 ordering reversal. The
guard change, pin, and `scripts/check_licenses.py` scope all belong to 002.

**Required:** change the citation to `PCR-I1.1-005-002` (or cite both only if both actually apply).

### CR-005-008 — MINOR — migration‑period `foreign_keys=OFF` is overridden, and the check order differs from the plan

`migrations.rs:470-473`:

```rust
// Best effort: every published migration sets `PRAGMA foreign_keys = ON`
// itself, so a script can override this. …
self.db.set_foreign_keys(false)?;
```

All three self‑transacting scripts set `PRAGMA foreign_keys = ON;` **before** their `BEGIN`
(`migrations/0002:3`, `0003:2`, `0004:2`), so the runner’s OFF is immediately reversed and 0002’s
`DROP TABLE workflow_edges` / `task_artifacts` rebuilds run with enforcement ON. The frozen plan
requires the opposite (`TASK-EXECUTION-PLAN.yaml:32`: “事务内必须 foreign_keys=OFF，提交后
PRAGMA foreign_key_check 必须为空，再恢复 ON”). Additionally `apply_pending` switches FK ON
(`migrations.rs:490`) **before** `post_check` runs `PRAGMA foreign_key_check`
(`migrations.rs:566`), the reverse of the plan’s order. The db scripts are designed and tested
with FK ON (Python fixtures do the same), so this is not a functional break — but the plan’s
stated control is not what the code does, and the code comment admits it.

**Required:** either update the plan to match the published scripts, or implement the stated order
(check while OFF, then enable), and make the comment state the real contract.

### CR-005-009 — MINOR — `load_migrations` doc claims a validation that does not exist

`migrations.rs:69-71`:

```rust
/// Keep this in step with `migrations/*.sql`. [`load_migrations`] rejects a file
/// without a declaration and a declaration without a file, and there is a test for
/// each direction.
```

`load_migrations` (`migrations.rs:154-257`) only iterates files present in the directory; it never
iterates `PUBLISHED_MIGRATIONS` to require a file for each declaration. A deleted `0003` file is
silently absent (the `loads_every_published_migration_in_order` test only guards the shipped
directory). “A declaration without a file” is **not** rejected, and there is no test for that
direction. That is a real safety‑relevant claim in a fail‑closed loader.

**Required:** add the declarations‑without‑files check (or correct the doc and rely on the
expected‑version post‑check, which does catch the shipped case).

### CR-005-010 — NIT — dangling “dev-only” comment with no dev‑dependencies

`src-tauri/crates/maestro-infrastructure/Cargo.toml:14-18` ends with:

```
# dev-only: the migration/backup tests must run against real database files ...
```

but there is no `[dev-dependencies]` section any more — this is the leftover from the removed
`tempfile` (the replacement is `src/sqlite/test_support.rs`). As written it reads as if a
dev‑dependency exists.

**Required:** delete or rewrite the comment to point at `test_support.rs`.

### CR-005-011 — NIT — checksum verification has no repo‑level “registered value” for first application

`migrations.rs:371-383` compares each file hash against the DB ledger
(`migration.NNNN.sha256`) — correct for already‑applied migrations and proven by
`editing_an_applied_migration_is_rejected`. `MigrationManifest` (`lib.rs:101-145`) exposes no
expected‑hash accessor, and `load_migrations` passes in the freshly computed hash
(`migrations.rs:207-209`), so for a first application there is nothing independent to compare
against. The plan’s “与登记值比对” is therefore only realized after the first apply. This is
acceptable given the README edit prohibition and the ledger check, but the wording in
`lib.rs:12-15` / the plan should be precise.

### CR-005-012 — NIT — restore leaves `-shm`/`-wal` sidecars next to the snapshot

`backup.rs:10-13` calls the snapshot a “sidecar‑free file”, but `restore` opens it with
`OpenFlags::SQLITE_OPEN_READ_ONLY` (`backup.rs:390-393`) while the snapshot is WAL‑mode (the
backup destination inherits the source header). A probe reproduced the behaviour: after the
read‑only open, `<snapshot>.db-shm` and `<snapshot>.db-wal` appear in the backup directory and are
not removed. Harmless for correctness (the main file’s sha is unchanged) but it is an unexpected
write into the backup store.

**Required:** open the snapshot with `immutable=1`/`SQLITE_OPEN_URI` (or document/clean up the
sidecars).

### CR-005-013 — NIT — G‑CLIENT deferral is recorded only in the plan; no 005 evidence artifact states it

PCR‑001 is correctly honoured: nothing in this diff claims a real‑client PASS, and the plan records
the deferral (`TASK-EXECUTION-PLAN.yaml:12-16`, `:203`: `gate_status=deferred_to_task_i1.1-016`,
`gate_status_deferred_to_task_i1.1-016`, `backfill_head_sha`). But the only evidence artifact added
is `evidence/baseline/BASELINE-VALIDATION-20261209T002404Z.md`, whose own caveat
(`:160-161`) says it is invalidated by any later commit and which is pinned to a different SHA
(`74a86f0…`, `:10`). Per the brief this is **not** a CR blocker, but the 005 completion evidence
must carry the literal `gate_status=deferred_to_task_i1.1-016` (never `PASS`).

## 4. Items verified as PASS (no finding)

- **Migration atomicity (wrapped path):** `migrations.rs:496-533` runs each non‑self‑transacting
  migration inside exactly one `Connection::transaction()` and commits only on full success;
  `execute_batch` failure rolls back. `0001` (no `BEGIN`) and `0002/0003/0004` (own
  `BEGIN IMMEDIATE`/`COMMIT`) are handled as two distinct shapes; the “cannot start a transaction
  within a transaction” detection is by SQLite’s own error (`migrations.rs:707-710`), not by
  grepping SQL. No double wrapping.
- **Per‑connection PRAGMAs:** every `Db` is created only through `Db::open`
  (`connection.rs:59-88`) which sets `busy_timeout`, `foreign_keys=ON` (read back and asserted) and
  `journal_mode=WAL` outside any transaction, asserted to be `wal` (`connection.rs:334-380`). The
  connection field is private; no path skips it.
- **Connection strategy:** one `Arc<Mutex<Connection>>` (`connection.rs:50-54`), `with`/`with_mut`
  accessors, no pool; documented as DB‑I1.1‑005‑004 and implemented accordingly.
- **Backup API, not file copy:** `backup::create_with_id` uses `rusqlite::backup::Backup` +
  `run_to_completion` (`backup.rs:258-275`); the contrast test
  `a_file_copy_loses_what_the_backup_api_keeps` (`backup.rs:599-633`) is real and passes the
  assertion that the online backup keeps the WAL‑resident row while the copied `.db` does not.
- **Backup metadata:** sidecar ties `backup_id`↔`schema_version`↔`snapshot_sha256`
  (`backup.rs:107-185`), `load` recomputes the sha and rejects tampering (`backup.rs:343-353`),
  ids are charset‑restricted and traversal‑rejected (`backup.rs:44-64`), existing ids are never
  overwritten (`backup.rs:243-251`), restore validates `expected_version` before touching the DB
  and auto‑backs‑up first (`backup.rs:374-410`). No arbitrary path or raw‑SQL surface.
- **Idempotency:** a second `migrate` is a no‑op and does not snapshot (`migrations.rs:947-977`);
  the ledger prevents 0002 re‑application (version gate + ledger plan, `migrations.rs:656-701`).
- **Stable error codes:** every mutation returns a `DbError` with one of the 13 `DB_*` codes
  (`mod.rs:45-95`); codes are unique (`mod.rs:150-173`).
- **Dependency/licence inventory:** `Cargo.lock` has exactly the 21 pinned third‑party packages
  and 7 local members (parsed independently); `tempfile` is absent; the set matches PCR‑002 §4
  exactly. Runtime tree matches the comment: `rusqlite` → 5 crates, `sha2` chain → 9, 14 runtime
  total (`cargo tree -p maestro-infrastructure -e normal --locked --offline`). I read the
  `license` field of all 21 crates from the registry `Cargo.toml`s: all `MIT`, `MIT OR
  Apache-2.0`, or `MIT/Apache-2.0` — inside `WHITELIST`; nothing outside the whitelist was pulled
  in.
- **Manifests:** `docs/SHA256SUMS.txt` has 254 unique entries; `docs/FILE_INDEX.txt` declares
  `File count: 254` and has 254 path lines; the two path sets are identical; I verified 15 hashes
  against `git cat-file blob HEAD:docs/<path>` including **all four manifest-covered** docs files
  changed by this PR (`09_…`, `TASK-I1.1-001/cargo-lock.sha256`, `TASK-I1.1-005/TASK-EXECUTION-PLAN.yaml`,
  `…/evidence/baseline/…`) and 11 samples — all match. Nothing self‑lists the two manifest files
  (consistent with the existing convention).
- **Doc sentence correction:** `docs/09_…md` now says the empty‑DB path is `0001 → 0003 → 0004`
  and that `0002` is the V1.1 data upgrade — this matches the module doc (`migrations.rs:1-27`)
  and the schema chain; it fixes the previous false claim.
- **`cargo-lock.sha256`:** `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256` equals
  sha256(`HEAD:src-tauri/Cargo.lock`) = `099d7fe1…`; `scripts/ci_plan_sync.py` will not go stale
  on LF.
- **`task_spec_sha256`:** verified with `git cat-file blob` (raw bytes, not the PowerShell text
  pipeline) — `e245b3e1…` equals sha256 of the card blob at `HEAD`/`main`; the plan and
  `tasks.yaml` claim agree.
- **`scripts/check_licenses.py` current tree:** `python scripts/check_licenses.py` →
  `PASS (Rust: 7 local members, 21 pinned third-party; node: …)`, exit 0.
- **`tests/test_schema_invariants.py`:** independently run → `ALL INVARIANT TESTS PASSED`,
  `foreign_key_check []`, exit 0.
- **G‑CLIENT:** no PASS is claimed anywhere; the approved deferral to TASK‑I1.1‑016 is recorded
  in the plan/PCR‑001; not a CR blocker per PCR‑001.

## 5. Commands run and limitations

Read‑only checks (no worktree writes; scratch only):

| Command | Result |
|---|---|
| `git rev-parse HEAD` / `git status --porcelain` | `a572853…`, clean |
| `git diff --name-status 4f71f57...a572853` | 16 files (table above) |
| `git diff main -- docs/tasks/tasks.yaml` | empty |
| `python scripts/check_licenses.py` | exit 0, PASS |
| `python tests/test_schema_invariants.py` | exit 0, ALL PASS |
| independent manifest verifier (scratch script) | 254/254/254, sets equal, 15/15 hashes match |
| independent Cargo.lock parser (scratch script) | 7 local + 21 third‑party, no duplicates, no `tempfile` |
| registry license-field read for all 21 crates | all MIT/Apache‑2.0 |
| `cargo tree -p maestro-infrastructure -e normal --locked --offline` | runtime tree as documented |
| duplicate‑version probe against real `rust_packages()` | bypass demonstrated (CR-005-004) |
| Windows open‑file delete probe (WAL, live connection) | `WinError 32` (CR-005-001) |
| WAL backup/restore mode probes | backup→WAL-dest restore works; snapshot inherits WAL and leaves sidecars on read‑only open (CR-005-012) |

**Limitation:** `cargo test -p maestro-infrastructure` could **not** be run in this reviewer
environment: the active toolchain is `stable-x86_64-pc-windows-gnu` and no C compiler (`gcc`/`cl`)
is on `PATH`, so the bundled‑SQLite build script fails. This is an environment limitation on my
side, not a test failure; G‑AUTO remains the QA verifier’s gate. The BLOCKER‑1 evidence therefore
rests on (a) the code path, (b) the bundled `sqlite3.c` share flags, and (c) a Windows probe using
the same SQLite Windows VFS, not on a Rust test run.

## 6. Required changes before APPROVE

1. **CR-005-001:** make fresh‑DB failure recovery actually discard the DB on Windows (close the
   handle / delete `-wal`+`-shm` / atomic replace) and assert the post‑failure state in a test.
2. **CR-005-002:** enforce `*.unstartable` at open (or explicitly document + test the 016 seam).
3. **CR-005-003:** add (a) failing migration on a populated DB → auto‑restore asserted by version
   and table set, (b) failing self‑transacting migration → rollback leaves no partial schema,
   (c) strengthen the fresh‑DB failure test.
4. **CR-005-004:** fix `check_licenses.py` to be keyed by `(name, version)` and detect duplicate
   names; add a negative test.
5. **CR-005-005 / -006 / -007 / -008 / -009 / -010:** correct the code/doc mismatches (rollback
   swallowing, restore post‑check atomicity/claim, PCR‑002 citation, FK order vs plan,
   `load_migrations` doc, dangling dev‑only comment).

## 7. Decision

**CHANGES_REQUESTED** at `a572853fff0386807d83e23357908effd1a1f701`.

The dependency/licence change, scope discipline, manifests, per‑connection PRAGMAs, single‑
connection design, backup‑API direction, metadata/checksum ledger, and most negative tests are
sound. The reason for rejection is concentrated in the fail‑closed migration path
(CR‑005-001/002/003) and the weakened licence guard (CR‑005-004); the remaining items are
truthfulness/cleanup defects.
