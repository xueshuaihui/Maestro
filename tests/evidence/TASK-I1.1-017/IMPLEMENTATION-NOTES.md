# TASK-I1.1-017 implementation notes (implementer, not verification evidence)

Task: Desktop↔maestro-daemon supervisor bridge and contract 1.6.0.
Frozen plan: docs/iterations/i1.1/TASK-I1.1-017/TASK-EXECUTION-PLAN.yaml.
Branch: feature/TASK-I1.1-017/claim-i1.1-017-e7a63580-d3ea-42b5-86e5-70b337112eae.
Base HEAD verified before work: 854b72d69c534ba2e8b56b1772b7dbe16ea9b97b.

## Work packages completed

- WP-A: contract 1.5.0 → 1.6.0, additive-only. ipc title, commands.yaml, events.yaml
  and desktop build_identity assertion now agree on 1.6.0. SystemStatus gains
  instance_id(string), pid/parent_pid/heartbeat_seq/uptime_ms(integer, minimum 0),
  heartbeat_at/started_at/reason(string). scan_state is unchanged, not re-added.
  required stays [daemon_state, db_state]; additionalProperties stays true;
  $defs=240, commands=143, events=60. Guards added to the two existing Python
  contract test files, including in-process negative self-checks.
- WP-B: maestro-daemon/src/supervisor.rs adds the frozen three-entry SupervisorApi
  seam, public types and RealDaemonSupervisor. No registry dependency was added;
  the crate remains dependency-free and parses the strict contract JSON in std.
  No single-instance lock, crash backoff, restart or zombie reaping was added.
- WP-C: desktop declares maestro-daemon as a local path dependency; src/bridge.rs
  delegates status, crash decision and shutdown through SupervisorApi, while the
  015 spawn_gate / stale-publication-no-respawn and publication cleanup remain
  implemented once in client.rs. One shared Supervisor is managed for both the
  bridge and the db.* commands. No new IPC command was registered.
- WP-D: frontend facade comments now describe contract 1.6.0 formalisation.
  asSystemStatus, the verbatim Daemon Health labels/buttons, ALLOWED_COMMANDS
  (exactly seven) and the RUNNING-only ready rule were preserved.
- WP-E: success and negative Rust tests, live --daemon integration test,
  additive-only Python guards and mutation self-checks. WP-F is intentionally
  not implemented by the implementer.

## Command and exit-code table (real runs in this worktree)

| Command | Exit |
|---|---:|
| python3 -m pip show pyyaml jsonschema | 0 |
| pnpm install --frozen-lockfile --dir src | 0 |
| pnpm --dir src run build | 0 |
| pnpm --dir src test | 0 |
| pnpm --dir src run typecheck | 0 |
| pnpm --dir src run lint | 0 |
| cargo test --manifest-path src-tauri/desktop/Cargo.toml | 0 |
| cargo test --workspace (cwd=src-tauri) | 0 |
| python3 tests/test_document_contracts.py | 0 |
| python3 tests/test_client_validation_contracts.py | 0 |
| python3 tests/test_schema_invariants.py | 0 |
| python3 tests/test_task_readiness.py | 0 |
| python3 tests/test_doc_encoding.py | 0 |
| python3 scripts/check_licenses.py | 0 |
| python3 scripts/lint_sql.py | 0 |
| cargo fmt --all -- --check (root workspace) | 0 |
| cargo fmt --manifest-path src-tauri/desktop/Cargo.toml -- --check | 0 |
| cargo clippy --workspace --all-targets -- -D warnings | 0 |
| cargo clippy --manifest-path src-tauri/desktop/Cargo.toml --all-targets -- -D warnings | 0 |
| cargo metadata (desktop, before and after, format-version 1) | 0 |

Cargo used CARGO_TARGET_DIR=D:/maestro-build/impl017-root for the root workspace
and D:/maestro-build/impl017 for the desktop workspace; MSVC stable 1.100.1.
The frontend dist was built before desktop cargo builds because generate_context!
requires it. Pnpm test ran 32 tests, all passing.

## Real source of each SupervisorSnapshot field

- instance_id, pid, parent_pid, heartbeat_seq, heartbeat_at, started_at:
  real runtime publication daemon.json read by RealDaemonSupervisor::read_publication.
  The live integration test asserts the published pid equals the OS child pid.
- uptime_ms, reason, scan_state, daemon_state: real system.getStatus JSON-RPC
  result from the loopback channel of the real --daemon process.
- correlation_id: command cid created by the bridge; it is the JSON-RPC request id
  and appears in the desktop and daemon stdout lines. The live test reconciles it
  against the actual daemon stdout line.
- db_state and active_runs are not part of the frozen snapshot; the bridge takes
  the complete Health projection from the existing client::Supervisor::status,
  which also reads a real getStatus reply. No field is computed by the UI.

Identity cross-check: probe_instance rejects a publication/getStatus instance_id
or pid mismatch with IDENTITY_MISMATCH instead of inventing a coherent snapshot.
Stale publication returns STALE_HEARTBEAT and issues no socket probe; a dedicated
test asserts the loopback received zero requests.

## Lock and dependency byte-change statement

cargo metadata for the desktop workspace changed from 418 to 419 packages. The
only added package is maestro-daemon 0.1.0 with source=null (local path). No
crates.io package was added or removed. desktop/Cargo.lock gains one local
[[package]] for maestro-daemon and one dependency edge from maestro-desktop;
root src-tauri/Cargo.lock is unchanged (sha256 c5e3f85c... before and after).
No MSI/tauri build was run by the implementer, so the release binary byte delta
was not measured here; it will necessarily change because the binary now links
the local supervisor crate.

## Five registration points (all still exactly seven commands)

- src-tauri/desktop/build.rs COMMANDS: 7
- src-tauri/desktop/capabilities/system-ipc.json allow-* entries: 7
- src-tauri/desktop/permissions/system-ipc.toml identifiers: 7
- src-tauri/desktop/src/lib.rs generate_handler! list: 7
- src/src/shared/api/ipc.ts ALLOWED_COMMANDS: 7

## Negative and mutation self-checks

- Scratch deletion of existing SystemStatus field daemon_state:
  python3 tests/test_document_contracts.py exit 1 with
  "SystemStatus: field drift missing=['daemon_state']"; git checkout restored the
  committed contract and the guard returned exit 0.
- Scratch retype of pid as string: same guard exit 1 with
  "pid type must be non_negative_integer, got 'string'"; restore returned exit 0.
- In-process guard copies reject deletion of daemon_state/db_state/active_runs/
  scan_state and pid retyping; test_schema_invariants.py repeats these checks.
- Bridge source guard asserts all three trait calls and the local path dependency
  remain present; an invalid shutdown mode returns IPC_INVALID_ARGUMENT without
  reaching the supervisor (tested).
- Stale publication, corrupt/absent publication, daemon unreachable and repeated
  shutdown are covered by crate tests; repeated shutdown in the live test returns
  ALREADY_STOPPED with a fresh cid and no second process exit.

## Known limitations

- The frozen three-entry trait has no idempotency-key parameter. RealDaemonSupervisor
  therefore uses the command cid as the JSON-RPC idempotency_key; the frontend key
  remains the client-side replay token and force-mode publication cleanup stays in
  client.rs. This preserves 015 behaviour without widening the frozen seam.
- Each live status observation performs two real getStatus round trips: one for
  the supervisor decision and one for the existing 015 health projection that
  supplies db_state/active_runs. Both are bounded by the 800 ms probe budget.
- CrashStatus is conservative (stale heartbeat only). Full single-instance lock,
  crash backoff/restart and zombie reaping remain TASK-I1.1-003 work behind the
  frozen trait.
- No macOS host was available. MSI/tauri build, G-CLIENT, G-E2E, G-SEC, QA/CR and
  all WP-F independent verification gates were NOT run by this implementer.
- scripts/ci_plan_sync.py and sha256sum -c docs/SHA256SUMS.txt were not used as
  gates here: this Windows checkout has core.autocrlf=true and those checks are
  known environment artefacts, not code defects.
