# TASK-I0.1-001 — Spike Client Harness (Tauri v2)

Real Tauri v2 desktop harness for Maestro I0.1 real-client verification:
main window, tray with exactly three items, close-to-tray lifecycle, a real
daemon child process with heartbeat, active-task quit protection, and a Scenario
Loader that dispatches manifests through registered adapters (the Harness
Foundation's own adapter plus per-task descriptors discovered from each task's
own spike directory) and reports `ADAPTER_UNAVAILABLE` for tasks whose adapter
does not exist.

- Bundle id: `com.maestro.spike.i0.1-001` (never `com.maestro.desktop`)
- Install target: `~/Applications` (never `/Applications`)
- Signing: ad-hoc, **not notarized, with the runtime flag** — `codesign -dvvv`
  reports `CodeDirectory v=20500 flags=0x10002(adhoc,runtime)` on **both** the
  build output and the installed bundle (the installer copies with `ditto` and
  does not re-sign), and `spctl -a -vvv -t exec` reports `rejected` with exit
  code 3; the first launch therefore needs an explicit user allow
  (系统设置 → 隐私与安全性 → 仍要打开, or right-click → 打开). See
  `adr/ADR-SPIKE-001-desktop-shell-platform.md` §4.

## Adding a scenario adapter without editing Harness source (DOC-044 §9)

Drop a descriptor into your own spike directory; nothing in this task changes:

```
spikes/i0.1/<TASK-ID>/adapter.json      # format: fixtures/adapter-descriptor.example.json
```

The Harness scans the spike root, validates the descriptor against a strict
allow-list (`binary_fingerprint` / `read_text_file` operations, relative paths
only, no shell shims, no argv metacharacters) and registers a generic adapter.
An invalid or missing descriptor keeps that task at `ADAPTER_UNAVAILABLE`.

### Spike root resolution order (QA N-5)

The `spike root` is the directory that contains `TASK-I0.1-###/` directories —
normally `<repo>/docs/spikes/i0.1`. **The app never assumes a path that only
existed on the build machine**: earlier builds embedded the compile-time
worktree path, so an installed `.app` pointed into a `/tmp` tree that could be
deleted, and every scenario needing `<root>/../../tasks/tasks.yaml` then blocked
with `AC_SET_UNVERIFIED`. The shipped app resolves in this order, first hit wins:

| # | Source | Where it comes from |
|---|---|---|
| 1 | `env` | `MAESTRO_SPIKE_ROOT` (absolute) — dev shells / CI |
| 2 | `saved` | the last root chosen with **Choose spike root…**, persisted in `~/Library/Application Support/com.maestro.spike.i0.1-001/spike-root.json` (survives restarts) |
| 3 | `bundle-relative` | `spikes/i0.1` next to the running app: `<.app>/Contents/Resources/spikes/i0.1`, then `<exe-dir>/Resources/spikes/i0.1`, then `<exe-dir>/spikes/i0.1` |
| 4 | `not_set` | nothing above exists: the Scenario Loader shows **not set** with this instruction instead of a path |

The Scenario Loader shows the resolved root, the source label (`env` / `saved` /
`bundle-relative` / `not set`) and the order itself at the top of the page. A
3xx env var that cannot be resolved, or a relative one, is reported as
`SPIKE_ROOT_INVALID` rather than silently ignored; a remembered root that has
been moved or deleted is skipped, reported in the panel note, and resolution
continues with step 3. The stock bundle ships **no** `spikes/i0.1` tree, so a
fresh install starts at `not_set` and the verifier picks the folder once.

`MAESTRO_CONFIG_DIR` overrides the config directory (only used by tests and by
anyone running several harnesses side by side).

Harness outcomes are `HARNESS_OBSERVED` (a machine-checked side effect this
build saw) and `NEEDS_HUMAN` (still needs a real click by the client verifier);
`PASS` belongs to the independent client report only.

## Layout

```
spikes/i0.1/TASK-I0.1-001/
  package.json / pnpm-lock.yaml / tsconfig.json / vite.config.ts / eslint.config.mjs
  index.html / src/            React + TS UI and pure, unit-tested logic
  src-tauri/                   Rust shell: tray, lifecycle, daemon, files, redaction
  fixtures/manifests/          foreign valid manifest + deliberately invalid manifest
  client-scenario.yaml         the four client scenarios (AC-01..04)
  client-harness/              entrypoint: install.sh / uninstall.sh / VERIFY.md
  scripts/install.sh           wrapper around client-harness/install.sh
  scripts/validate_evidence.py single-task evidence validator
  adr/                         ADR draft + platform behaviour matrix
  evidence/                    summary.md / environment.json / result.json
```

## Local build preconditions (measured on this host)

| Requirement | Value / note |
|---|---|
| OS | macOS 26.6.2 (25G83), **x86_64 only** (no aarch64 target installed) |
| Xcode / CLT | 26.5 (17F42) |
| Rust | rustc / cargo 1.98.1 |
| Node / pnpm | Node 22.23.4, pnpm 12.5.1 (`corepack enable pnpm`) |

**Cargo source replacement is mandatory on this machine.** The default crates.io
sparse index hangs forever through the local proxy (measured: 17 min, no
progress). Use env vars only — never commit or write a global mirror config:

```bash
export CARGO_SOURCE_CRATES_IO_REPLACE_WITH=rsproxy-sparse
export CARGO_SOURCE_RSPROXY_SPARSE_REGISTRY="sparse+https://rsproxy.cn/index/"
```

If every dependency is already in the local cargo cache, running cargo fully
offline is faster and deterministic: `CARGO_NET_OFFLINE=true pnpm build`.

## Icons (generated, never committed)

`tests/test_doc_encoding.py` requires every file under `docs/` to be strict
UTF-8, so the PNG/ICNS/ICO icons cannot be committed. They are drawn
deterministically by `scripts/generate-icons.py` (`pnpm icons`) and
`pnpm build` runs that step first. Run `pnpm icons` once before calling
`cargo build` / `cargo test` directly — `tauri::generate_context!` embeds the
default window icon at compile time.

## Reproduce

```bash
cd <repo>/docs

# 0) pnpm shim (idempotent, no sudo)
corepack pnpm --version            # expect 12.5.1

# 1) dependencies (lockfile is committed)
pnpm --dir spikes/i0.1/TASK-I0.1-001 install
pnpm --dir spikes/i0.1/TASK-I0.1-001 icons     # generate the icon set (git-ignored)

# 2) the three frozen gate commands from the task card
pnpm --dir spikes/i0.1/TASK-I0.1-001 test        # vitest, 78 assertions, no cargo
pnpm --dir spikes/i0.1/TASK-I0.1-001 lint        # eslint, 0 warnings
pnpm --dir spikes/i0.1/TASK-I0.1-001 typecheck   # tsc --noEmit, strict

# 3) Rust tests (network-free with the mirror vars or CARGO_NET_OFFLINE=true)
pnpm --dir spikes/i0.1/TASK-I0.1-001 test:rust

# 4) build the real .app (ad-hoc signed)
pnpm --dir spikes/i0.1/TASK-I0.1-001 build       # = tauri build
# artifact: src-tauri/target/release/bundle/macos/Maestro Spike Harness I0.1-001.app

# 5) install into ~/Applications and print the build fingerprint
bash spikes/i0.1/TASK-I0.1-001/scripts/install.sh

# 6) validate this task's evidence only
python3 spikes/i0.1/TASK-I0.1-001/scripts/validate_evidence.py
```

`scripts/install.sh` prints the resolved `.app` path, bundle id, binary SHA-256,
the **installed bundle's** `codesign -dvvv` flags line, the `spctl -a -vvv -t
exec` verdict plus exit code, the first-launch requirement, and the
`build_fingerprint` emitted by the binary itself (`--print-build-info`). The
verifier compares that fingerprint with the app's status bar and About panel, and
the printed signature values must match `evidence/environment.json` verbatim.

Do **not** use `tests/test_i0_1_evidence.py` as this task's gate: it requires all
seven I0.1 evidence packages and is red by design until TASK-I0.1-007 finishes
(PLAN-REVIEW (b) #6, risk R-07).

## Client verification (not performed by the implementer)

Scenarios `CLIENT-TASK-I0.1-001-01..04` in `client-scenario.yaml` must be
executed by an independent `client_operation_verifier` with real mouse and
keyboard on this OS. The implementer's own runs are recorded as `NOT_TESTED`
in `evidence/result.json` (DOC-044 §7-8). Start at
`client-harness/VERIFY.md`.

## Known limitations

See `adr/platform-behavior-matrix.yaml` (rendered in the app's
"Platform & Limitations" page) and `adr/ADR-SPIKE-001-desktop-shell-platform.md`.
Headline: Intel x86_64 only, ad-hoc un-notarized signing with the runtime flag
(Gatekeeper still rejects it until the user allows it), single OS, no auto-update,
no Accessibility-driven UI automation.
