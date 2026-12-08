# SEC2-I1.1-005 — Independent Security review, round 2

| Field | Value |
|---|---|
| `sec_id` | `SEC2-I1.1-005-20261208T171019Z` |
| `reviewed_head_sha` | `038630f1d43b5e073e2c4130be30b3f1769041ee` (PR #70) |
| Base / round-1 head | `main` @ `4f71f57` / `a572853fff0386807d83e23357908effd1a1f701` |
| Task / gate | `TASK-I1.1-005` / **G-SEC** |
| Role | Independent Security reviewer, round 2 (not round 1, not any implementer) |
| Worktree | `C:/Users/xuesh/.maestro/worktrees/maestro-impl-005` — **read-only**; `git rev-parse HEAD` = above, `git status --porcelain` empty before and after |
| Host | Windows 10.0.26200, `x86_64-pc-windows-gnu`; cargo/rustc `1.100.1`; Python 3.12.14 |
| Scratch | `C:/Users/xuesh/.maestro/scratch/i1.1-005-verify/sec2/` (all copies, mutation and builds happened only here; `CARGO_TARGET_DIR` under scratch) |
| **Verdict** | **PASS_WITH_NON_BLOCKING_RESIDUAL** (round-1 MAJORs SEC-01 and SEC-03 **CLOSED**; one new MINOR guard-hardening residual `SEC-R2-01`, one pre-existing NIT `SEC-R2-02`; no BLOCKER) |

**What would make the residual blocking:** (a) if the reviewed `Cargo.lock` itself contained a sourceless/path package or a duplicate, (b) if any 005 consumer exposed `Db::open_for_restore` / `Db::clear_unstartable` to untrusted input (there is none today; 016 must keep it operator-only), or (c) if a Unix build shipped with SEC-05's umask-derived file modes to a multi-user host.

---

## 1. Adjudication of round-1 findings (SEC-01 … SEC-06)

| id | round-1 sev | round-2 status | Code at `038630f` that justifies it | Independent evidence |
|---|---|---|---|---|
| **SEC-01** duplicate pinned `name@version` collapapsed by name-keyed dict | MAJOR | **CLOSED** | `scripts/check_licenses.py:124-150`: `locked = Counter((name, version) …)` vs `pinned = Counter(PINNED_RUST_DEPENDENCIES.items())`; explicit multi-version diagnostic. | Probe **(a)** duplicate `libc` 0.2.190 → exit 1; **(a2)** byte-identical duplicate `rusqlite@0.43.0` → exit 1. §3.1. |
| **SEC-02** pin ignores source kind (`git`/`[patch]` at same `name@version`) | MINOR | **CLOSED** | `scripts/check_licenses.py:50-52,152-160`: every third-party block must have `source == CRATES_IO_SOURCE`. | Probe **(b)** git branch source → exit 1; **(n)** alternative registry → exit 1; path/git `[patch]`/`[replace]` lock effects → exit 1. §3.1/3.2. |
| **SEC-03** Windows fresh-DB discard deletes an open file (os error 32); partial schema remains | MAJOR | **CLOSED** | `connection.rs:320-407` `reset_to_empty()` (pub(crate)) drops every user object through the live connection, rolls back an open txn, checkpoints WAL, restores `foreign_keys=ON`; `migrations.rs:689-735` `recover(None)` now calls it instead of `remove_file`. | Independent Windows probe: error now says “fresh database restored to its empty pre-migration state”; `schema_version=None`, `table_names=[]`, `has_user_tables=false`, file 16 384 B, marker written; deleting the still-open file still reproduces raw OS error **32**, proving the old approach was impossible. §4. |
| **SEC-04** `.unstartable` written but not honoured; escape hatch unusable | MINOR | **CLOSED** | `connection.rs:81-96` `Db::open` refuses with `Unstartable`; `connection.rs:77-79` `open_for_restore` is the explicit bypass; `connection.rs:292-313` `clear_unstartable`; `migrations.rs:368-384` `migrate` refuses on a live marked handle; `backup.rs:460-461` verified restore clears the marker. | Probe: `Db::open` → `Unstartable`; `MigrationRunner::migrate` on the live marked handle → `Unstartable` and marker kept; `open_for_restore` does **not** clear by itself; after `clear_unstartable` a normal open succeeds. §5. |
| **SEC-05** DB/backup files rely on process umask (no 0600/0700) | MINOR | **OPEN — accepted residual** (not changed by the fix) | No `set_permissions`/mode code in `connection.rs`/`backup.rs`; new marker also uses `std::fs::write`. | Defensible for the V1.0 per-user Windows daemon (NTFS ACLs inherited from the user profile), **not** fully defensible on Unix: umask 022 still yields 0755 dirs / 0644 files. Acceptance is valid only with a 016 acceptance criterion: canonical per-user data dir + `0700` dirs / `0600` files on Unix. The fix made nothing worse (same class, same locations). |
| **SEC-06** unbounded snapshot retention / RAM-hashed snapshot / connection held during copy | MINOR | **OPEN — accepted residual** (not materially changed) | `backup.rs:302` still `read_file` (whole snapshot in RAM), `:273` `run_to_completion`, no pruning. `pre_restore = self.create(db)` already existed at `a572853:387`; the fix adds at most one extra full copy on the rare post-check-rollback path. | Acceptance is defensible for a local desktop DB at V1.0 and the safety snapshot is the documented mitigation; 016 must add retention/pruning (including `pre_restore` snapshots) and consider streaming the digest. Not a regression from this fix. |

No round-1 finding is still open in its original (blocking) form. SEC-07/08/09 remain accepted NITs from round 1 and were not touched in substance by this fix; the new error/marker text adds no new class of exposure (see §7).

---

## 2. New attack surface introduced by `git diff a572853...038630f`

New/changed public API in the crate:

| surface | visibility | reachability today | assessment |
|---|---|---|---|
| `Db::reset_to_empty` (`connection.rs:330`) | `pub(crate)` — **not** public API, not re-exported in `sqlite/mod.rs` | only `MigrationRunner::recover(None)` (`migrations.rs:698`), which is only reached when `fresh_database == true`, i.e. `!has_user_tables()` was proven before applying (`migrations.rs:406-451`) | **Cannot be used to destroy user data.** It drops only objects that the failed run itself created on an empty database. An external crate (016/daemon) cannot call it at all. `has_user_tables()` errors abort `migrate` before any plan/recovery, so a “looks fresh” bypass would have to make `sqlite_master` lie. No untrusted path exists in 005 (no IPC/CLI; no crate depends on `maestro-infrastructure`). |
| `Db::open_for_restore` (`connection.rs:77`) | `pub` | **no non-test caller** (grep over `src-tauri`) | Intentional, documented escape hatch. Not reachable from untrusted input in 005. **016 handoff:** must be an operator-only recovery command, never an IPC method. |
| `Db::clear_unstartable` (`connection.rs:300`) | `pub` | production callers only after verification: `migrate` success (`migrations.rs:457`), restore success (`backup.rs:461`), recovered restore (`migrations.rs:720`); tests use it directly | Deletes only `<db>.unstartable`; it cannot reset or alter the database. Abuse would require untrusted code that can already call public crate APIs; none exists. **016 handoff:** do not expose over IPC; a client must not be able to unmark a corrupt DB. |
| marker-driven open (`connection.rs:81-96`, `migrations.rs:368-384`) | production path | every ordinary open/migrate | Fail-closed on both entry points; verified at runtime (§5). The escape hatch is a separate explicit call and does not clear by itself. |
| restore rollback-to-safety-snapshot (`backup.rs:412-459`) | production path | `BackupStore::restore` | **No widened inconsistency window.** The safety snapshot is taken before anything is written (`:400`); if the copy fails before `SQLITE_DONE`, SQLite rolls back the destination write transaction (`sqlite3.c:10083-10088`: “If sqlite3_backup_step() has not yet returned SQLITE_DONE, then any active write-transaction on the destination database is rolled back”), so the live DB is unchanged. After a successful copy the live DB is a valid DB at the snapshot's version until the post-check confirms or rolls back; a crash in that window leaves a valid DB, not a half state. If the rollback itself cannot be proven, the DB is marked unstartable (`backup.rs:436-458`). |
| restore error-path gap (`backup.rs:412`, `:425`) | production path | only a **crafted/malformed snapshot** (same-user writer, already the accepted SEC-09 threat model) | `db.schema_version()?` can return early on a non-TEXT `schema_meta.value` without rollback or marker. Pre-existing at `a572853:412`; the new doc comment (“if even that rollback cannot be proven, marked unstartable”) overstates the guarantee for this read-error case. Recorded as **SEC-R2-02 (NIT)**, not a regression and not reachable with snapshots produced by `BackupStore::create` (which always writes TEXT/absent). |
| stale-sidecar cleanup (`backup.rs:498-510`) | private helper | `create_with_id`, `restore` | **Path handling safe.** Every argument is `store.dir.join(format!("{id}.db"))` or `{id}.meta`, with `BackupId` restricted to `[A-Za-z0-9._-]`, ≤128, no `..`, no leading `.` (`backup.rs:46-67`); it only appends `-wal`/`-shm` to that path, so it can only remove `<store>/<id>.db-wal|shm` inside the store. It never receives `db.path()`. Best-effort (`let _`) and cannot lose committed data (the online backup writes every page into the main file; test `a_stale_snapshot_sidecar_is_ignored_and_removed` passes). Note for 016: `BackupStore::new(dir)` accepts a caller-supplied directory — keep the backup dir distinct from the data dir. |
| marker write failure | production path | `mark_unstartable` (`connection.rs:274-290`) | Error is reported in the returned `DbError` (“marker: FAILED”); recovery (reset/restore) still runs first. A half state survives unmarked only if marker **and** recovery both fail, which in practice implies the DB writes failed too; error is surfaced to the caller. 016 must treat a failed `migrate` as fatal and not open the DB for use. |
| concurrent `migrate` on cloned handles | production path | no consumer in 005 | Marker check and clearing are not serialized across threads (the single connection mutex serialises each DB op, not the whole runner). Single-instance is guaranteed by 003, but multi-thread startup should serialize migration in 016. Handoff note, not a 005 finding. |

---

## 3. Licence guard — independent adversarial probes

Harness: scratch copy `sec2/guard/` (`scripts/check_licenses.py` = repo bytes, `src-tauri/Cargo.lock` = repo bytes, `src/node_modules` = junction to the real install so the node half really runs). The repo was never modified. Driver: `sec2/guard/probe_guard.py` (stdlib Python); raw output `sec2/guard/probe_output.txt`, console `sec2/guard_stdout.txt`.

### 3.1 Required attack cases (all must be non-zero; control 0)

| # | case | exit | diagnostic (exact) |
|---|---|---|---|
| control | unmodified copy | **0** | `check_licenses: PASS (Rust: 7 local members, 21 pinned third-party; node: …)` |
| (a) | duplicate version of pinned `libc` (`0.2.190` inserted before `0.2.191`) | **1** | `Cargo.lock has an unpinned third-party crate: libc@0.2.190 …` + `Cargo.lock resolves libc to multiple versions ['0.2.190', '0.2.191']; D-K7' pins exactly one …` |
| (a2) | byte-identical duplicate of pinned `rusqlite@0.43.0` | **1** | `Cargo.lock has an unpinned third-party crate: rusqlite@0.43.0 …` |
| (b) | `rusqlite@0.43.0` re-sourced from `git+https://github.com/attacker/rusqlite?branch=main#deadbeef` | **1** | `third-party crate rusqlite@0.43.0 comes from 'git+…'; only 'registry+https://github.com/rust-lang/crates.io-index' is pinned …` |
| (c) | extra crate `not-in-inventory@9.9.9` absent from inventory | **1** | `Cargo.lock has an unpinned third-party crate: not-in-inventory@9.9.9 …` |
| (d) | pinned `version_check@0.9.5` removed | **1** | `pinned crate version_check@0.9.5 is gone from Cargo.lock …` |
| (e1) | extra sourceless local member `maestro-sneaky` added | **1** | `Cargo.lock members drift: got [7 expected + 'maestro-sneaky'] expected [7]` |
| (e2) | expected local member `maestro-ipc` removed | **1** | `Cargo.lock members drift: got [6] expected [7]` |
| (p) | inventory-side pin drift (scratch guard copy changed) | **1** | `unpinned third-party crate: libc@0.2.191` + `pinned crate libc@0.2.192 is gone` |

**Every required case fails closed; the control passes.** This confirms the FIX-LOG §2/§4 claims for SEC-01/SEC-02.

### 3.2 Lockfile/YAML-shape probes (what the code does for each)

| shape | code behaviour | exit |
|---|---|---|
| `[[package]]` with `source = null` | `^source = "([^"]+)"` does not match a bare `null` → block counted as a **local member** → member-set drift | 1 |
| `[[package]]` with `source = ""` | same (regex requires ≥1 char) → member drift | 1 |
| source line **omitted** (what a path/`[patch]` produces) | same → member drift + “pinned crate … is gone” | 1 |
| source line indented / not at column 0 | same → member drift | 1 |
| `version` omitted | version becomes `"?"` → unpinned `name@?` + pin-gone | 1 |
| block with `source` but no `name` | `Cargo.lock has a package block without a name` | 1 |
| `[patch.crates-io]` section **appended to `Cargo.lock`** | inert text; no new `[[package]]` | 0 (inert; Cargo ignores `[patch]` in a lockfile — the real control is the lock effect, below) |
| `[replace]` section **appended to `Cargo.lock`** | same | 0 (inert) |
| real `[patch]`/`[replace]` with a **path** replacement (lock entry has no source) | sourceless → member drift | 1 (probe i) |
| real `[patch]`/`[replace]` with a **git** replacement | `source = "git+…"` → non-registry source | 1 (probe b) |
| replacement from an **alternative registry** | non-crates.io source | 1 (probe n) |
| checksum stripped but source/version intact | guard passes (`checksum` is not the licence guard's control) — `cargo metadata --locked` on that lock exits **101** (`cannot update the lock file … because --locked was passed`), so CI/build integrity is not silently lost | 0 / cargo 101 |

Therefore SEC-02 is closed **at the Cargo.lock level** for every shape that Cargo can actually resolve. The guard never reads `Cargo.toml`/`.cargo/config.toml`; the repo has no `.cargo/config.toml`, and the machine-level user config that replaces crates.io with a mirror is environment, not repo content (see §8 limits).

### 3.3 New guard-shape hole found: member check is a **name set**

Probe **(l):** append a second sourceless package that **reuses an expected member name**:

```text
[[package]]
name = "maestro-domain"
version = "9.9.9"
dependencies = ["evil"]
```

→ guard exit **0** (PASS). `scripts/check_licenses.py:101-122` accumulates members as `set[str]` and compares only names; a duplicate name at a different version (or a replacement block) leaves the set identical.

I confirmed this is reachable with a genuine Cargo-generated lock, not just a hand-written one: in scratch I added a path crate `evil-local` outside the workspace root with `name = "maestro-domain"`, `version = "9.9.9"`, added `maestro-domain = { path = "../../../evil-local", version = "9.9.9" }` to `maestro-ipc`, ran `cargo generate-lockfile --offline` (exit 0, “Locking 22 packages”), and the resulting lock has **29** blocks with **two** `maestro-domain` blocks. The guard on that lock: **exit 0**. This is reported as **SEC-R2-01**.

---

## 4. SEC-03 — Windows fresh-DB discard, independent reproduction

Scratch copy of the tracked tree (`git archive HEAD` → `sec2/repo/`), plus an integration probe `sec2/repo/src-tauri/crates/maestro-infrastructure/tests/sec3_probe.rs` using only the crate's **public** API (so it also demonstrates that `reset_to_empty` is not part of the public API). Command (scratch target dir; MinGW `gcc` on `PATH` only to compile the bundled SQLite amalgamation):

```text
cargo test -p maestro-infrastructure --test sec3_probe --offline --locked -- --nocapture
→ exit 0; 1 passed
```

Raw output:

```text
PROBE error_code=MigrationFailed
PROBE error=[apply migration 0003_v1_2_to_v1_3.sql: near ";": syntax error in CREATE TABLE broken (id INTEGER PRIMARY KEY;
 at offset 43; recovery: fresh database restored to its empty pre-migration state at C:\Users\...\maestro.db
 (no user tables, no schema version); the unstartable marker is kept until an operator restores a snapshot or calls
 Db::clear_unstartable; marker: written]
PROBE schema_version=None
PROBE tables=[]
PROBE has_user_tables=false
PROBE marker=true
PROBE file_exists=true
PROBE file_len=16384
PROBE marker_body="code=DB_MIGRATION_FAILED\ndetail=apply migration 0003_v1_2_to_v1_3.sql: near \";\": syntax error in CREATE TABLE broken (id INTEGER PRIMARY KEY;  at offset 43\n"
PROBE delete_while_open_err=Some("另一个程序正在使用此文件，进程无法访问。 (os error 32)") raw_os_error=Some(32)
PROBE migrate_refusal_code=Unstartable
PROBE open_refusal_code=Unstartable
PROBE after_escape version=None tables=[]
```

Interpretation:

* `recover(None)` no longer calls `remove_file`; it reaches the pre-migration invariant **in place** through the live connection. The frozen output contract (schema version and table set are the pre-migration database's), i.e. empty/`None`, holds.
* The **old** path is still demonstrably impossible: a `remove_file` on the still-open database returns raw OS error **32** (`ERROR_SHARING_VIOLATION`) — exactly round-1's defect. The fix works around it rather than depending on it.
* The marker is written first, the file is retained but empty, and an ordinary `Db::open` refuses it until the verified restore or the documented escape hatch.
* The crate's own regression test `a_failing_migration_leaves_the_fresh_database_empty_and_unstartable` passes in the same run (§6), and the implementer's FIX-LOG claim (fail-closed fresh path) is verified.

---

## 5. SEC-04 — marker enforcement on open/migrate and the escape hatch

Production code (not test-only): `Db::open` → `open_internal` marker check `connection.rs:81-96`; `MigrationRunner::migrate` marker check `migrations.rs:368-384`. The independent probe exercised both production paths:

* fresh `Db::open` on the marked file → `DbErrorCode::Unstartable` (`PROBE open_refusal_code=Unstartable`), with a message that tells the operator both sanctioned ways forward;
* `MigrationRunner::migrate` on the **live marked handle** → `Unstartable` (`PROBE migrate_refusal_code=Unstartable`) and the marker is still present afterwards — a retry cannot touch the file;
* `Db::open_for_restore` opens the marked file **without** clearing the marker (`assert!(escape.is_marked_unstartable())` in the probe), so it is a deliberate bypass, not a second fail-open;
* `clear_unstartable` then allows a normal `Db::open`, which shows the hatch is usable and idempotent (double-clear is `Ok`, `connection.rs:302-304`).

Untrusted-caller analysis: no IPC, contract, CLI or client code exists in 005; no crate in the workspace depends on `maestro-infrastructure` (grep over `src-tauri`; `src-tauri/desktop` has no dependency on it). Therefore `open_for_restore` and `clear_unstartable` cannot be reached by an untrusted caller **within this task's surface**. They are public Rust API and 016 will consume them: the 016 condition is that both stay operator-only and are never mapped to an IPC method. `reset_to_empty` is `pub(crate)`, so 016 cannot reach it even if it tried.

---

## 6. Fix-log claims re-verified (the ones in G-SEC scope)

| claim (FIX-LOG) | independent result |
|---|---|
| SEC-01/CR-005-004 multiset `Counter` hardening | `PASS` — probes (a)/(a2) exit 1 |
| SEC-02/CR-005-004 source pin | `PASS` — probes (b)/(n) exit 1 |
| SEC-03/CR-005-001 in-place reset on Windows | `PASS` — §4; old delete still returns os error 32 |
| SEC-04/CR-005-002 marker enforced + escape hatch | `PASS` — §5 |
| CR-005-006 restore post-check rolls back to safety snapshot | `PASS` — crate test `a_restore_that_fails_its_post_check_rolls_back_to_the_safety_snapshot` passes; SQLite destination-rollback semantics cited in §2 |
| CR-005-012 sidecar cleanup | `PASS` — tests `a_stale_snapshot_sidecar_is_ignored_and_removed` and `restore_brings_back_a_deleted_row` (sidecar assertions) pass; path derivation safe (§2) |
| “maestro-infrastructure 50 tests” | `PASS` — `cargo test -p maestro-infrastructure --offline --locked` in the scratch tree: **50 passed; 0 failed; 0 ignored**, plus the 1 probe and 0 doc-tests. |
| `cargo fmt`/clippy/workspace test/CI | **NOT_TESTED by me** (G-AUTO/G-INT own those; I did not run `cargo test --workspace` or clippy, and did not build in the read-only worktree). |
| docs `SHA256SUMS`/`FILE_INDEX` regeneration, tasks.yaml | tasks.yaml verified untouched (§7); the two docs manifests were not re-verified (G-INT scope). |

---

## 7. Unchanged-but-in-scope checks

| # | check | method | result |
|---|---|---|---|
| 1 | Licence reconciliation 21/21 | Independent `ast` parse of the inventory + registry `Cargo.toml` `license`/`license-file` for each of the 21 crates (`sec2/reconcile2.py`) | **PASS** — 28 lock blocks = 7 members + 21 third-party; 21/21 names+versions match; every licence is `MIT` and/or `Apache-2.0`; no `license-file`; all 21 sources crates.io and all 21 checksums are 64-hex. Output: `sec2/reconcile2_out.txt`. |
| 2 | `bundled` still active, no system SQLite | `cargo tree -e features -i libsqlite3-sys --offline` in scratch; `LIBSQLITE3_SYS_USE_PKG_CONFIG` empty; build compiled `sqlite3.c` via `cc`/MinGW | **PASS** — `libsqlite3-sys feature "bundled"` ← `rusqlite feature "bundled"` ← `maestro-infrastructure`. Test exe byte-scan: `sqlite3.dll`=0, `winsqlite3.dll`=0, `libsqlite3.so`=0. |
| 3 | No build-time download | `libsqlite3-sys-0.40.0/build.rs` inspected; `--offline --locked` build succeeded; lock has no `sqlite3-src`/fetch crate | **PASS** — build.rs only `fs::copy`/`fs::write`; no `Command`/http/curl/wget. |
| 4 | No secrets/PII in DB, ledger, sidecar, logs | `sec_data_probe.rs` (public API): migrate a fresh DB, dump every `schema_meta` row, create a snapshot, read the sidecar, byte-scan DB/snapshot. Grep for logging calls in `sqlite/`. | **PASS** — ledger rows are exactly `schema_version`, `migration.NNNN.sha256` (64-hex), `migration.NNNN.applied_at` (20-char ISO-8601 UTC); sidecar is exactly the 7 audited fields with `source_digest` = SHA-256 of the path (no path, no username); DB/snapshot contain no path, no username, no `password`/`secret` value; **zero** logging macros in `sqlite/`. (`lease_token` appears only as a schema identifier, not a value.) |
| 5 | `Cargo.lock` supply-chain shape | lock parser; manifest scan; diff | **PASS** — `version = 4`; 28 blocks; 21 registry blocks all with `source = registry+https://github.com/rust-lang/crates.io-index` and 64-hex checksum; 0 git sources; 0 `[patch]`/`[replace]`; no `git=`/`branch=`/`rev=` in any `src-tauri` manifest; repo has no `.cargo/config.toml`. Lock digest `099d7fe1…4d3b` matches `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256`; **lock unchanged between `a572853` and `038630f`**. |
| 6 | `docs/tasks/tasks.yaml` untouched | `git diff 4f71f57...HEAD -- docs/tasks/tasks.yaml` | **PASS** — empty. |
| 7 | A′ scope discipline | `git diff --name-status a572853...038630f` | **PASS** — only `docs/`, `scripts/check_licenses.py`, `src-tauri/Cargo.toml`, `src-tauri/crates/maestro-infrastructure/{Cargo.toml,src/sqlite/*}`. No `contracts/`, `src/`, `src-tauri/desktop/`, `maestro-ipc`/`maestro-daemon` change, no IPC command, no client surface. |
| 8 | Accessibility | scope check | **NOT_APPLICABLE** — TASK-I1.1-005 adds no client surface (no IPC command, no `contracts/commands.yaml`/`ipc.schema.json`, no UI, no `src-tauri/desktop`); G-CLIENT is deferred to 016 by PCR-I1.1-005-001 (A′), so there is no accessibility surface on this SHA. Stated explicitly as required. |
| 9 | Worktree integrity | `git rev-parse HEAD`, `git status --porcelain` | **PASS** — `038630f1d43b5e073e2c4130be30b3f1769041ee`, clean before and after; all mutation/build confined to `sec2/`. |

---

## 8. Findings (new in round 2)

### SEC-R2-01 — MINOR (non-blocking, guard hardening) — the “exactly seven local members” check is a name set, so a Cargo-resolved path package can reuse a member name and pass
- **Evidence:** `scripts/check_licenses.py:101-122` builds `members: set[str]` from sourceless `[[package]]` blocks and compares it to `EXPECTED_RUST_MEMBERS`; duplicates of an expected name are invisible. Probe (l): a second sourceless `maestro-domain@9.9.9` block → guard exit **0**. End-to-end: a real `cargo generate-lockfile --offline` over a scratch workspace with a path crate named `maestro-domain@9.9.9` produced a 29-block lock with two `maestro-domain` blocks; the guard passed that lock (exit 0). The extra package would be compiled and is not covered by the inventory/licence assertion.
- **Impact:** a deliberate PR can add a local/vendored crate (whose own manifest may declare any licence) without the guard noticing, as long as it reuses one of the seven expected names. It still requires adding a crate directory + a manifest dependency (visible in review), and the current lock has exactly 28 blocks / 7 members / 0 path packages, so this SHA is unaffected.
- **Recommended fix (small):** compare members as a `Counter` of `(name, version)` too (and/or reject any duplicate name among sourceless blocks, and assert exactly 7 member blocks). Optionally assert that every member block is one of the known workspace package paths.
- **Why non-blocking:** no present defect in the reviewed lock; the control still fails closed for all third-party/registry/git/patch re-sourcing, duplicate versions, removals and ordinary member additions (§3).

### SEC-R2-02 — NIT (pre-existing robustness/doc gap) — `restore`'s post-copy `schema_version()` read can return without rollback or marker
- **Evidence:** `backup.rs:412` `let observed = db.schema_version()?;` and `backup.rs:425` `if db.schema_version()? == …` propagate a `PostCheckFailed` read error before the rollback/`mark_unstartable` logic. Already present at `a572853:412`; the new doc comment at `backup.rs:369-380` claims “if even that rollback cannot be proven, the database is marked unstartable instead”, which is not true for this read-error path.
- **Impact:** only a hand-crafted snapshot whose `schema_meta.value` is non-TEXT (same-user writer; already the accepted SEC-09 threat model) can trigger it; snapshots produced by `BackupStore::create` cannot. Not executed at runtime (would require forging a checksummed snapshot); recorded by code inspection. No inconsistent DB is left — the live DB is a valid copy of the snapshot — but it is not rolled back and not marked.
- **Recommendation:** map a `schema_version()` error in `restore` to the same post-check-failure path (rollback → unstartable), or adjust the doc comment to scope the guarantee to a successful read.

No BLOCKER and no new MAJOR was found.

---

## 9. What I did not test (honest limits)

- Did **not** run `cargo test --workspace`, `cargo fmt --check` or `cargo clippy -D warnings` (G-AUTO/G-INT own them), and did not run GitHub CI (pinned 1.98.1); I ran the affected crate in a scratch copy (50 tests + 2 probes) with local 1.100.1.
- Did **not** test macOS/Linux behaviour of `reset_to_empty`; the implementation is OS-independent and the previous failure was Windows-specific, but the product's Linux CI path was not exercised here.
- Did **not** execute the SEC-R2-02 crafted-snapshot path (code inspection only, as stated).
- Did **not** test `.cargo/config.toml` `[source …] replace-with` vendoring semantics. The repo has no `.cargo/config.toml`; this machine's **user-level** config replaces crates.io with a mirror (rsproxy) and the lock still records crates.io + checksums. The licence guard does not inspect `.cargo/config.toml`; recorded as a control limitation for 016/CI hardening, not as a finding against this SHA.
- Did **not** audit the separate `src-tauri/desktop` workspace lock (pre-existing, out of 005 scope; round 1 recorded that the guard does not cover it).
- Did **not** re-verify docs `SHA256SUMS.txt` / `FILE_INDEX.txt` regeneration (G-INT).

---

## 10. Verdict

**PASS_WITH_NON_BLOCKING_RESIDUAL.**

The fix genuinely closes all four round-1 SEC findings that had code-level defects: the licence guard now compares `(name, version)` as a multiset and pins the source to crates.io and fails closed on every required adversarial case and on every Cargo-resolvable lock shape; the Windows fresh-DB recovery restores the empty pre-migration state through the live connection (reproduced, with evidence that the old delete-based path is impossible); the `.unstartable` marker is enforced by production `Db::open` **and** `MigrationRunner::migrate`, with an explicit, non-automatic, unreachable-from-untrusted-input escape hatch; and the restore path now rolls back to its safety snapshot or marks the database unstartable.

The new surface is contained: `reset_to_empty` is crate-private and only runs on a proven-empty database, `open_for_restore`/`clear_unstartable` have no consumer in 005 and must stay operator-only in 016, and the sidecar cleanup cannot escape the validated backup-store path. The one new residual (`SEC-R2-01`) is a guard-shape hardening gap with no present defect in the reviewed lock; the accepted SEC-05/06 residuals remain defensible for a V1.0 per-user Windows daemon if 016 owns the canonical data directory/permissions and backup retention.

— Independent G-SEC reviewer, round 2, `SEC2-I1.1-005-20261208T171019Z`
