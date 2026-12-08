# SEC-I1.1-005 — Security / Performance / Accessibility review

| Field | Value |
|---|---|
| `sec_id` | `SEC-I1.1-005-20261208T165153Z` |
| `reviewed_head_sha` | `a572853fff0386807d83e23357908effd1a1f701` |
| Base | `main` @ `4f71f57` (PR #70) |
| Repo / worktree | `C:/Users/xuesh/.maestro/worktrees/maestro-impl-005` (read-only; `git status --porcelain` empty before/after) |
| Role | Independent Security/Performance/Accessibility reviewer (G-SEC), not the implementer |
| Host | Windows 10.0.26200, x86_64-pc-windows-gnu, rustc 1.100.1 (cargo), CI pin 1.98.1 |
| Scratch | `C:/Users/xuesh/.maestro/scratch/i1.1-005-verify/sec/` (all mutation and builds happened only here) |
| Final verdict | **PASS_WITH_NON_BLOCKING_RESIDUAL** (no BLOCKER; 2 MAJOR, 4 MINOR, 3 NIT — see findings) |

## 1. Evidence table

| # | Item | Method | Result | Evidence ref |
|---|---|---|---|---|
| 1a | Dependency delta: lock ↔ `PINNED_RUST_DEPENDENCIES` | Independent Python parser (`reconcile.py`, does not import the guard) + `cargo metadata --locked --offline` | **PASS** — 28 blocks = 7 local members + 21 third-party; 21/21 names and versions match; 0 lock-only, 0 pin-only, 0 drift, 0 member drift; every registry block has a `crates.io` source + 64-hex checksum; every local block has no source | `reconcile_output.txt`, `cargo_tree_normal.txt` |
| 1b | Licence truth from package metadata | Read `license`/`license-file` from `~/.cargo/registry/src/rsproxy.cn-*/<crate>-<version>/Cargo.toml` for all 21; cross-checked crates.io API | **PASS** — SPDX set is exactly {MIT, Apache-2.0}; 21/21 inside `WHITELIST`; no `license-file`-only entry; no other licence term | `reconcile_output.txt` §license, `cratesio_yanked.txt` |
| 1c | Guard fails closed (required paths) | Ran a **scratch copy** of `scripts/check_licenses.py` against a **scratch copy** of `Cargo.lock`; repo never edited | **PASS** — added unpinned crate, removed pinned crate, version drift, inventory-side drift and local-member drift all exit `1` with the expected diagnostic; control copy exits `0` | `guard_negative_output.txt` |
| 1d | Guard duplicate-version / source-kind hardening | Same scratch harness, adversarial cases | **FAIL-OPEN (recorded, SEC-01/SEC-02)** — a second, lower version of a pinned crate before the pinned block exits `0`; changing `rusqlite`'s source to a `git+…branch=main` URL at the same `0.43.0` exits `0` | `guard_duplicate_version_hole.txt`, `guard_git_source_hole.txt` |
| 1e | `WHITELIST` not weakened | Diff base vs head | **PASS** — identical 7-entry frozenset (`Apache-2.0, MIT, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, MPL-2.0`); node-side code unchanged; no licence exception added | `git diff 4f71f57 a572853 -- scripts/check_licenses.py` |
| 1f | `bundled` SQLite, no system `libsqlite3` | `cargo tree -e features -i libsqlite3-sys`; `libsqlite3-sys` `build.rs` dispatch; offline build; string scan of the built probe exe | **PASS** — `libsqlite3-sys feature "bundled"` is active via `rusqlite feature "bundled"`; `build_bundled::main` compiles the vendored `sqlite3/sqlite3.c` (SQLite 3.54.1) with `cc`; `cargo build --offline --locked` succeeded; built exe contains `sqlite3.dll` ×0 (no dynamic system SQLite) | `cargo_tree_features.txt`, `binary_strings.txt`, `probe_output.txt` |
| 1g | No build-time download | `build.rs` inspected (no `Command`/`http`/download in `build_bundled`); offline build with `--offline` succeeded; no `sqlite3-src` crate in the lock; amalgamation present in the crate tarball (9,582,521 bytes) | **PASS** | registry `libsqlite3-sys-0.40.0/build.rs` lines 80–175; `cargo_tree_normal.txt`; build log |
| 2 | Secret / data-handling hygiene | Full read of `sqlite/*.rs`; grep for `println!/eprintln!/log::/tracing::/dbg!` and secret-ish literals | **PASS** — no logging at all in 005; ledger rows are only `migration.NNNN.sha256` + `.applied_at`; backup sidecar is `backup_id, schema_version, created_at_utc, source_digest (SHA-256 of path), sizes, snapshot_sha256`; no row data dumped; no secret/PII written by this task | `migrations.rs:301-327`, `backup.rs:91-122`, `connection.rs:244-260` |
| 3 | Filesystem / path safety | Code read + boundary reasoning + the crate's own negative tests | **PASS (with findings)** — `BackupId` restricted to `[A-Za-z0-9._-]`, ≤128, rejects `..` and leading `.`; paths are `store.dir.join(id + suffix)`; restore resolves only through `BackupStore`, never through metadata-supplied paths; metadata `backup_id` must equal the requested id; snapshot existence refuses overwrite | `backup.rs:35-82, 225-251, 325-360, 368-429`; tests at `backup.rs:520-527, 555-587` |
| 4 | Fail-closed semantics | Code read + independent Windows probe (`sec_recovery_probe.rs`, scratch copy of the crate) | **PASS for the enumerated controls, with recorded defects** — checksum mismatch aborts (`migrations.rs:371-383`); restore refuses a mismatched `expected_version` (`backup.rs:375-385`); failed migration returns an error, writes `.unstartable`, and recovers from the pre-migration snapshot (`migrations.rs:432-462, 614-652`); restart-time honoring is **NOT_TESTED in 005** (no process startup; deferred to 016, see SEC-04); fresh-DB discard is broken on Windows (SEC-03) | `probe_output.txt`, `migrations.rs:371-383, 432-462, 615-628`, `backup.rs:375-385` |
| 5 | Resource / DoS sanity | Code read | **PASS (with MINOR)** — `busy_timeout = 5 s` on every open (`connection.rs:19, 339-342`); ledger growth bounded (2 rows × 4 migrations); migration files bounded by the repo (max 70,317 B); backup count is unbounded and the whole snapshot is read into memory, single connection blocked for the copy (SEC-06) | `connection.rs:19, 339-342`; `backup.rs:243-318, 325-360`; `migrations.rs:301-327` |
| 6 | Accessibility | Scope check | **NOT_APPLICABLE** — TASK-I1.1-005 adds **no client surface**: no IPC command, no `contracts/commands.yaml` / `ipc.schema.json` change, no `src-tauri/desktop` change, no UI. G-CLIENT is deferred to TASK-I1.1-016 by approved PCR-I1.1-005-001 (A′), so there is no accessibility surface on this SHA to test | `TASK-EXECUTION-PLAN.yaml:40-46, 199-216`; changed-file list |
| 7 | Build / supply-chain consistency | Lock block parser; `cargo metadata --locked --offline`; manifest scan; crates.io yanked API | **PASS** — lock `version = 4`; 28 blocks, all registry blocks carry `source = registry+https://github.com/rust-lang/crates.io-index` and a checksum; **no `[patch]`, no `git`/`branch`/`rev` dependency in any workspace manifest**; all 21 versions report `yanked=false` on crates.io; `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256` matches the raw lock digest `099d7fe1…4d3b` | `reconcile_output.txt`, `cratesio_yanked.txt` |

## 2. Licence reconciliation (lock ↔ inventory ↔ real metadata)

`src-tauri/Cargo.lock` = 7 local members + **21** third-party; `PINNED_RUST_DEPENDENCIES` = **21**. Match is 1:1, no extra/missing/drift. `cargo metadata` independently resolved 21 registry + 7 local packages.

| crate | version | lock source | license (registry `Cargo.toml`) | crates.io | yanked | ok |
|---|---|---|---|---|---|---|
| rusqlite | 0.43.0 | crates.io | MIT | MIT | false | ✅ |
| libsqlite3-sys | 0.40.0 | crates.io | MIT | MIT | false | ✅ |
| bitflags | 2.13.2 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| fallible-iterator | 0.3.0 | crates.io | MIT/Apache-2.0 | MIT/Apache-2.0 | false | ✅ |
| fallible-streaming-iterator | 0.1.9 | crates.io | MIT/Apache-2.0 | MIT/Apache-2.0 | false | ✅ |
| smallvec | 1.16.6 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| sha2 | 0.10.9 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| digest | 0.10.7 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| crypto-common | 0.1.7 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| block-buffer | 0.10.4 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| generic-array | 0.14.7 | crates.io | MIT | MIT | false | ✅ |
| typenum | 1.20.1 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| cfg-if | 1.0.5 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| cpufeatures | 0.2.17 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| cc | 1.13.0 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| shlex | 2.0.1 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| find-msvc-tools | 0.1.17 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| pkg-config | 0.3.34 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| vcpkg | 0.2.15 | crates.io | MIT/Apache-2.0 | MIT/Apache-2.0 | false | ✅ |
| libc | 0.2.191 | crates.io | MIT OR Apache-2.0 | MIT OR Apache-2.0 | false | ✅ |
| version_check | 0.9.5 | crates.io | MIT/Apache-2.0 | MIT/Apache-2.0 | false | ✅ |

**SPDX set: {MIT, Apache-2.0} only.** The `MIT/Apache-2.0` slash form is the historical (non-SPDX) expression used by some crates; both tokens are inside `WHITELIST`, and no third token appears. `WHITELIST` is byte-identical to base (verified by diff). All 21 crates are `yanked=false` on crates.io at review time.

## 3. Fail-closed negative-test output (scratch copy)

The repo copy was never modified. The guard under test and its lock are scratch copies under `guard-test/`; the node side is a junction to the repo's `src/node_modules` so the control is a real full run.

```text
=== control (unmodified copy) ===
exit: 0
  check_licenses: PASS (Rust: 7 local members, 21 pinned third-party; node: ...)

=== unpinned crate added ===
exit: 1
  check_licenses: FAIL
  - Cargo.lock has an unpinned third-party crate: not-in-inventory@9.9.9
    (D-K7' requires an explicit inventory entry; review its license first)

=== pinned crate removed from lock ===
exit: 1
  - pinned crate version_check@0.9.5 is gone from Cargo.lock
    (drop the inventory entry in the same change that removes it)

=== pinned crate version drifted ===
exit: 1
  - pinned crate libc moved: pinned 0.2.191, locked 0.2.190
    (re-review the license, then update the pin)

=== local member drift ===
exit: 1
  - Cargo.lock members drift: got [...7 members + 'maestro-sneaky'] expected [...7 members]

=== inventory pin drift (guard copy edited, lock unchanged) ===
exit: 1
  - pinned crate libc moved: pinned 0.2.192, locked 0.2.191
```

All six required paths are fail-closed (`guard_negative.py` → `ALL NEGATIVE TESTS PASS: True`). Two adversarial cases **fail open** and are reported as SEC-01/SEC-02:

```text
# SEC-01: duplicate name, extra lower version inserted before the pinned block
$ python scripts/check_licenses.py     # scratch copy
guard exit = 0
check_licenses: PASS (Rust: 7 local members, 21 pinned third-party; ...)

# SEC-02: pinned name@version re-sourced from a git branch
$ python scripts/check_licenses.py     # scratch copy
guard exit = 0
check_licenses: PASS (Rust: 7 local members, 21 pinned third-party; ...)
```

The actual reviewed lock has no duplicate names and no non-crates.io source, so the **current** dependency set is exactly the reviewed 21.

## 4. Fail-closed recovery probe (independent reproduction)

A scratch-only integration test (`cargo-meta/src-tauri/crates/maestro-infrastructure/tests/sec_recovery_probe.rs`) exercises a fresh DB whose `0001` commits and whose `0003` then fails. Raw output:

```text
PROBE error=[DB_MIGRATION_FAILED] apply migration 0003_v1_2_to_v1_3.sql: near ";": syntax error
            in CREATE TABLE broken (id INTEGER PRIMARY KEY;\n at offset 43;
            recovery: could not discard fresh database: 另一个程序正在使用此文件，进程无法访问。 (os error 32);
            marker: written
PROBE db_file_exists_after_recovery=true
PROBE tables_after_recovery=["alpha", "schema_meta"]
PROBE unstartable_marker=true
PROBE marker_body="code=DB_MIGRATION_FAILED\ndetail=apply migration 0003_v1_2_to_v1_3.sql: ..."
PROBE recovery_discarded_file=false
test result: ok. 1 passed
```

Interpretation: the **marker is written** (fail-closed signal present) and the caller gets a hard error, but the fresh-DB discard at `migrations.rs:621-627` fails on Windows because the `Db` still holds the connection open. The bundled SQLite 3.54.1 opens the database with `FILE_SHARE_READ | FILE_SHARE_WRITE` and **not** `FILE_SHARE_DELETE` (`sqlite3.c` lines 52443 and 53698), so `std::fs::remove_file` returns `ERROR_SHARING_VIOLATION` (os error 32). This is SEC-03. On Unix the unlink succeeds (different semantics), so Linux CI would not see it.

## 5. Findings

### SEC-01 — MAJOR — `check_licenses.py` collapses duplicate crate names, so an extra version of a pinned crate can pass
- **Evidence:** `scripts/check_licenses.py:104-106` stores `third_party[name] = version` in a dict keyed by **name only**. A second `[[package]]` block with the same name overwrites the first. Inserting `libc@0.2.190` before the pinned `libc@0.2.191` (exactly the order Cargo writes) leaves the dict at `0.2.191` and the guard exits `0` — reproduced in `guard_duplicate_version_hole.txt`.
- **Impact:** D-K7′ / PCR-002 claims “任何新增、删除或改版——包括传递依赖——都会让 CI 变红”. A legitimate scenario (two dependents require different versions of the same crate) can add an unreviewed version while the guard stays green. The current lock has one version per name, so this SHA's resolved set is still exactly the reviewed 21.
- **Fix (small):** parse into `list[(name, version)]` and compare `Counter(...)` against `Counter(PINNED.items())`, or key the dict by `(name, version)` and reject any name with more than one version.

### SEC-02 — MINOR — the guard pins name@version but not the source kind
- **Evidence:** `scripts/check_licenses.py:104` only tests that a `source = ` line exists; the value is never checked. Replacing `rusqlite`'s registry source with `git+https://github.com/attacker/rusqlite?branch=main#1111…` at the same `0.43.0` still exits `0` — reproduced in `guard_git_source_hole.txt`.
- **Impact:** a `[patch]`/git-source substitution to an unpinned branch would not be caught by the inventory if the version string is unchanged. The reviewed lock has **zero** git sources (all 21 are `registry+https://github.com/rust-lang/crates.io-index`), so there is no present defect.
- **Fix:** require `source == "registry+https://github.com/rust-lang/crates.io-index"`, or record the expected source in the inventory.

### SEC-03 — MAJOR — fresh-DB failed-migration recovery cannot discard the DB on Windows; partial schema remains
- **Evidence:** `migrations.rs:615-628` `recover(None)` calls `std::fs::remove_file(self.db.path())` while `Db` (`connection.rs:50-54, 84-87`) still owns an open `Connection`. Bundled SQLite opens DB files without `FILE_SHARE_DELETE` (`sqlite3.c:52443, 53698`), so on Windows the delete fails with os error 32. Independent probe: DB file still exists with tables `["alpha","schema_meta"]`, marker written, recovery string “could not discard fresh database …”.
- **Impact:** the code comment (“the only way the next start sees a clean slate rather than a half schema”) is false on the primary supported OS. The fail-closed **marker is still written first** (`migrations.rs:449`) and no user data exists on this path, so this is not a BLOCKER for G-SEC; it does violate the task output contract “库文件的 schema version 与表集合保持不变” and leaves a partial schema on disk whose safety depends on 016 honoring the marker (see SEC-04).
- **Fix:** drop/reset the connection before removing (e.g. `Db` consume on the recovery path, or reopen after close), delete `-wal`/`-shm` sidecars too, and add an assertion to `a_failing_migration_leaves_nothing_behind` that the fresh DB file/schema is actually gone.

### SEC-04 — MINOR — the `.unstartable` marker is written and exposed, but not honored by `Db::open`, and can become an operational wedge
- **Evidence:** `Db::open` (`connection.rs:59-88`) never calls `is_marked_unstartable`; no code path outside `MigrationRunner` consults the marker. `clear_unstartable` is `pub(crate)` (`connection.rs:263`); a successful public `BackupStore::restore` (`backup.rs:368-429`) does not clear it, and `migrate`'s no-op early return (`migrations.rs:389-414`) does not clear it either. `unstartable_marker()` is public, so 016 *can* delete the file manually, but the controlled API is inaccessible.
- **Impact:** after a failed recovery that leaves the marker, restoring a good snapshot does not un-mark the DB; a caller must delete the sidecar by path. Combined with SEC-03, a caller that trusts `Db::open` can use a partial DB. The marker's *existence* is fail-closed; its *honoring* is deferred to 016 and not structurally enforced.
- **Recommendation:** make `Db::open` refuse (return `DB_UNSTARTABLE`) when the marker exists, and add a public `clear_unstartable`/`recover` API intended for use only after a verified restore. 016 must gate startup on the marker if 005 is not changed.

### SEC-05 — MINOR — created DB/backup files and directories rely on the process umask
- **Evidence:** `Connection::open` (snapshot), `std::fs::write` (metadata/marker), `create_dir_all` (DB parent at `connection.rs:63`, backup dir at `backup.rs:212`) — no `set_permissions`/`0700`/`0600`. On Windows, ACLs are inherited from the per-user profile (sane); on Linux/macOS, a default `022` umask yields `0755` dirs and `0644` files, so another local user could read the DB or snapshots.
- **Recommendation:** create the per-user data/backup directory `0700` and files `0600` on Unix; the 016 data-dir owner should decide the canonical location.

### SEC-06 — MINOR — backup/restore resource cost and retention are unbounded
- **Evidence:** `BackupStore::create`/`load` call `std::fs::read` on the whole snapshot to hash it (`backup.rs:295, 343`), so memory peaks at the DB size; `run_to_completion(PAGES_PER_STEP, Duration::ZERO, None)` (`backup.rs:269-273, 404-408`) holds the single connection mutex for the entire copy with no pause/cancel; every `create` mints a new id and nothing prunes old snapshots.
- **Impact:** a large DB or repeated `db.backup` calls can block all DB access, spike memory, or fill the disk. Low likelihood on a local desktop DB; recorded, not a blocker.
- **Recommendation:** stream the SHA-256 instead of reading the file into a `Vec`, consider a cooperative pause/progress callback and a retention/count cap, and surface the size before an operator-triggered backup.

### SEC-07 — NIT — absolute paths appear in error messages and in `BackupRecord` `Debug`
- **Evidence:** e.g. `connection.rs:67, 78`, `backup.rs:249, 262, 282, 308, 431`, `migrations.rs:158, 192`; `BackupRecord` derives `Debug` over `snapshot_path`/`metadata_path`.
- **Impact:** local desktop diagnostics/logs may carry the username-bearing absolute path. The backup metadata sidecar deliberately avoids this (`backup.rs:96-101` hashes the path) — good — but `DbError`/`Debug` output is not redacted. No secret leaks; SQLite errors expose table/column names, not row data.
- **Recommendation:** if 016 attaches logs to bug reports, redact path prefixes at the logging boundary (the client scenario already says “sanitized logs”).

### SEC-08 — NIT — Windows reserved device names pass `BackupId` validation
- **Evidence:** `BackupId::new` (`backup.rs:44-64`) accepts `CON`, `NUL`, `AUX`, `COM1`, … (ASCII alphanumeric, no `..`, no leading `.`). `snapshot_path` becomes `<dir>/CON.db`, which Windows resolves to the device, not a file. No traversal/escape is possible; the failure is a confusing `BackupFailed`.
- **Recommendation:** reject the reserved basenames (case-insensitive) or append a fixed suffix that still yields a non-reserved name.

### SEC-09 — NIT — snapshot checksum covers the `.db` bytes only, and is integrity, not authenticity
- **Evidence:** `load` hashes the `.db` file (`backup.rs:343-353`) but not any `-wal`/`-shm` sidecar; the metadata is plain text with no signature. Anyone who can write the backup directory can rewrite both snapshot and metadata consistently.
- **Impact:** adequate against truncation/accidental corruption (the stated goal), not against a same-user writer. The sidecars are normally checkpointed away when `create` drops its destination connection, so the gap is narrow.
- **Recommendation:** document the threat model in the 016 diagnostics surface; if stronger integrity is needed, sign the metadata with a per-user key.

## 6. Non-security observations (out of G-SEC, for the parent)

- `src-tauri/desktop/` is a separate workspace with its own 406-package `Cargo.lock`; `check_licenses.py` scans only `src-tauri/Cargo.lock`. This predates 005 (PCR-I1.1-015-002) and is unchanged by this SHA, so it is not a finding against 005 — but the D-K7′ control does not cover the desktop workspace.
- `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256` matches the lock bytes (`099d7fe1…4d3b`), so the CI digest guard is consistent.
- The CI `license whitelist` step is real: `.github/workflows/ci.yml:106-107` runs `python3 scripts/check_licenses.py`.
- Upstream `libsqlite3-sys` honours `LIBSQLITE3_SYS_USE_PKG_CONFIG` and will link the system SQLite even with `bundled` enabled (`build.rs:81-85`). Neither the repo nor CI sets that variable (verified), so the bundled guarantee holds here; a hostile build environment could override it. CI hardening option: set `LIBSQLITE3_SYS_USE_PKG_CONFIG=0` explicitly or assert the `bundled` feature in CI.

## 7. What I did not test (honest limits)

- **Did not run the repo's `cargo test --workspace`** (G-AUTO / G-INT own that; running it would write into the read-only worktree). I compiled `maestro-infrastructure` and ran one scratch-only integration probe from a copy, using `CARGO_TARGET_DIR` under scratch.
- **Did not test on macOS/Linux.** SEC-03 is Windows-specific by construction; Unix unlink semantics differ and should be re-checked if the product adds Unix targets.
- **Did not execute the G-CLIENT surface** — 005 has none (see item 6).
- **Did not run CI** (rust 1.98.1); local toolchain is 1.100.1. `cargo build --offline --locked` succeeded locally.
- **Did not audit the desktop workspace lock** (out of scope, pre-existing).
- **Could not test a real mid-restore I/O failure**; SEC-06's “restore failure may leave the live DB partially overwritten” is reasoning from SQLite's backup API semantics plus the absence of a rollback/marker in `BackupStore::restore` (`backup.rs:401-422`), not an executed reproduction. The pre-restore snapshot is taken first (`backup.rs:387`), which is the mitigation.

## 8. Verdict

**PASS_WITH_NON_BLOCKING_RESIDUAL.**

The reviewed SHA introduces exactly the 21 reviewed crates (all MIT and/or Apache-2.0, none yanked, all from crates.io), adds no secret/PII handling, scopes backup ids and restore targets to the store directory, sets a 5 s busy timeout, verifies migration checksums, refuses a mismatched restore version, and writes the `.unstartable` marker before recovery. No BLOCKER was found.

Two MAJOR findings are recorded as **non-blocking for this SHA** but must be fixed in follow-up: **SEC-03** (fresh-DB recovery cannot delete the open DB on Windows; the marker still fails closed) and **SEC-01** (the licence guard silently accepts a duplicate version of a pinned crate). SEC-03 should be fixed before TASK-I1.1-016 ships the daemon startup path, and 016 must gate startup on `is_marked_unstartable()` (SEC-04). SEC-01/SEC-02 should be fixed in the same change as the next dependency update, since the current lock is clean.

— Independent G-SEC reviewer, `SEC-I1.1-005-20261208T165153Z`
