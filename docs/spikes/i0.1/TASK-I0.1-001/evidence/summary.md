# TASK-I0.1-001 — Spike evidence summary

- Task: `TASK-I0.1-001` (Tauri v2 desktop shell + real-client Scenario Harness)
- Author of this package: **Fix Implementer** (round 2); original package by the Desktop Implementer
- Machine: macOS 26.6.2 (25G83), x86_64, Intel; no Apple Silicon evidence
- Build under test: `97df127` (`git_sha_short=97df127`, built_at_utc `2026-12-05T10:10:12Z`); the evidence commits sit on top and touch no application source
- Overall `status` in `result.json`: **NOT_TESTED** — the independent
  `client_operation_verifier` has still not executed `CLIENT-TASK-I0.1-001-01..04`.

## 1. Problem

I0.1 needs a real Tauri desktop client that can be installed on the first OS,
perform a close-to-tray / tray-menu / daemon / explicit-quit lifecycle, and load
other tasks' Scenario Manifests while showing real results, errors and redacted
logs. AC-01..04 are all real-window claims, so automated tests alone cannot
close them.

## 2. Method

1. Self-contained pnpm project in `spikes/i0.1/TASK-I0.1-001/` with the three
   frozen card commands, plus Rust unit tests and a real `.app` build.
2. Tauri v2 shell: `CloseRequested → hide`, tray menu with exactly three items,
   app menu About/Quit routed through the frontend, explicit quit path.
3. Daemon: same binary with `--daemon`, spawned at app start under an exclusive
   spawn lock, heartbeat every second, self-exit when the parent disappears.
4. Scenario Loader with **declarative per-task adapters discovered from each
   task's own write scope** (`<spike-root>/<TASK-ID>/adapter.json`); a task
   without a valid descriptor resolves to `ADAPTER_UNAVAILABLE`.
5. Per-run metadata is persisted under the app data dir, and a verifier-driven
   "Export evidence bundle" copies screenshots/recordings the verifier selected.
6. All automated gates executed, then the app was built, installed into
   `~/Applications`, and the **installed bundle's** signature and Gatekeeper
   verdict measured (implementer smoke only).

## 3. Results — commands and exit codes (measured)

| # | Command (cwd = `<repo>/docs`) | Exit | Observed |
|---|---|---|---|
| 1 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 test` | **0** | 9 files, 78 tests passed (vitest) |
| 2 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 lint` | **0** | eslint, 0 errors / 0 warnings |
| 3 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 typecheck` | **0** | tsc --noEmit, strict |
| 4 | `CARGO_NET_OFFLINE=true cargo test --offline --manifest-path spikes/i0.1/TASK-I0.1-001/src-tauri/Cargo.toml` | **0** | 43 Rust tests passed |
| 5 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 test:rust` (fresh path: `git archive HEAD` → /tmp/clean-001, icons absent) | **0** | icons regenerated first, then 43 tests pass |
| 6 | `pnpm --dir spikes/i0.1/TASK-I0.1-001 build` (release, `pnpm icons && tauri build`) | **0** | 2 m 24 s; `.app` 4.92 MiB, ad-hoc signed with the runtime flag |
| 7 | `bash spikes/i0.1/TASK-I0.1-001/scripts/install.sh` | **0** | installed to `~/Applications`; prints both artifacts' signature lines, `codesign_flags`, `spctl_verdict`, spctl's real exit code (3) and a matching re-check |
| 8 | `python3 spikes/i0.1/TASK-I0.1-001/scripts/validate_evidence.py` | **0** | this package only (includes the host block and the base64 screenshot hashes) |
| 9 | `git diff --stat 97df127..HEAD -- docs/spikes/i0.1/TASK-I0.1-001/src docs/spikes/i0.1/TASK-I0.1-001/src-tauri/src` (cwd = `<repo>`) | **0** | empty output: the evidence commits change no application source. The paths are the real ones; the previous `-- src src-tauri/src` form matches nothing in this layout and exits 0 without output whatever the tree contains (CR N-5) |

Artifact identity — measured on **both** artifacts (the `pnpm build` output and the
`ditto`-installed bundle); they are identical because `install.sh` no longer
re-signs the copy, and the installer aborts if they ever differ:

```
build output:  src-tauri/target/release/bundle/macos/Maestro Spike Harness I0.1-001.app
installed:     /Users/xuesh/Applications/Maestro Spike Harness I0.1-001.app
bundle:        com.maestro.spike.i0.1-001        (production app: com.maestro.desktop, untouched)
version:       0.1.0                             (CFBundleShortVersionString)
architecture:  Mach-O thin x86_64
size:          5056 KiB bundle / 5073152 bytes executable / 4.92 MiB Tauri bundle
binary sha256: 8fb688922680c38ecc304d0feb93d3b5d6dc9cd51c70fc034ffaa38d402825f0   (same in both)

codesign -dvvv (build output AND installed bundle — same token):
  Identifier=com.maestro.spike.i0.1-001
  Format=app bundle with Mach-O thin (x86_64)
  CodeDirectory v=20500 size=39419 flags=0x10002(adhoc,runtime) hashes=1225+3 location=embedded
  Signature=adhoc
  TeamIdentifier=not set
  Runtime Version=26.5.0
  Sealed Resources version=2 rules=13 files=6

spctl -a -vvv -t exec (both), exit=3 (re-run: 3):
  /Users/xuesh/Applications/Maestro Spike Harness I0.1-001.app: rejected

gatekeeper_first_launch_requirement: ad-hoc signed, NOT notarized, WITH the runtime
  flag (flags=0x10002(adhoc,runtime)). Gatekeeper still rejects an ad-hoc bundle;
  the verifier must allow it manually: 系统设置 → 隐私与安全性 → 仍要打开, or
  right-click the app → 打开 → 打开. No xattr/quarantine bypass is used anywhere.

fingerprint:   {"built_at_utc":"2026-12-05T10:10:12Z","git_sha":"97df127e2361ba11cbc35c1c3976939ce092fe74","git_sha_short":"97df127","product":"Maestro Spike Harness I0.1-001","version":"0.1.0"}
```

The `.app` is **not** committed (`docs/.gitignore` ignores `target/`, and
`tests/test_doc_encoding.py` forbids binaries under `docs/`); the reproduction
path is source + lockfile + `scripts/`.

## 4. What was actually observed in the real window (implementer smoke)

### 4.0 Re-measured on the final build `97df127` (N-3, 2026-12-05T10:12–10:14Z)

The three daemon capabilities used to rest on a pre-F-5 binary. They were re-run
on the build recorded above, with the process table as the witness (`ps` itself
is denied in the implementer's sandbox, so liveness is `kill -0` + `pgrep`):

| Step | Time (UTC) | Observation |
|---|---|---|
| launch | 10:12:46 | `open <installed .app>` exit 0; app pid **25061** |
| autostart | 10:12:47 | daemon pid **25067** (`--daemon --data-dir … --parent-pid 25061`), `harness.log`: "app spawned daemon pid=25067", "daemon started pid=25067 parent=Some(25061)" |
| heartbeat | 10:12:52 → 10:12:54 → 10:13:01 | `heartbeat.json` seq **6 → 8 → 15**, `updated_at` advancing, `correlation_id=sess-25061-…` |
| kill daemon | 10:13:02 | `kill -TERM 25067` exit 0 |
| recovery | 10:13:05 / 10:13:10 | heartbeat frozen at **seq 15 / 10:13:01Z** (still frozen 2 s later); `kill -0 25067` → "no such process" (the child was **reaped**, not a zombie — it is gone from the process table); app pid 25061 **still alive**; Diagnostics showed `STOPPED`, pid 25067, reason "process 25067 is not alive; last heartbeat at 2026-12-05T10:13:01Z" (screenshot 04) |
| kill app | 10:14:01 | `kill -TERM 25061` exit 0; `kill -0 25061` → "no such process" |

Second session for the parent-death path:

| Step | Time (UTC) | Observation |
|---|---|---|
| relaunch | 10:14:09 | app pid **26128**; daemon pid **26133** at 10:14:10 |
| heartbeat | 10:14:15 → 10:14:17 | seq **6 → 8** |
| kill app | 10:14:17 | `kill -TERM 26128` exit 0 |
| daemon self-exit | 10:14:18 | `harness.log`: "daemon exiting: parent 26128 is gone (now 1) correlation_id=sess-26128-…"; `kill -0 26133` → "no such process" |

The app was left installed and **not running** (both pids absent at 10:14:21Z).

Verified — process/OS level:

- The menu-bar tray icon and the main window were visible on screen
  (screenshots 01 and 02, see the provenance note below).
- A `--daemon --data-dir … --parent-pid …` child process appeared and
  `heartbeat.json` carried `{pid, started_at_utc, updated_at_utc, seq,
  correlation_id}` with `seq` advancing while the app ran.
- Killing the daemon left the app alive and the Diagnostics page switched from
  `RUNNING` to `STOPPED` with the reason
  `process 45718 is not alive; last heartbeat at 2026-12-05T09:03:05Z`
  (screenshot `03-daemon-stopped-after-kill.png`).
  *This exposed a real defect first: the killed daemon stayed a zombie, so the
  page showed `UNKNOWN`. Fixed in `dbaaff7` by `try_wait`-ing the child; the
  screenshot above is from that fixed build.*
- Killing the app made the daemon exit by itself and log
  `daemon exiting: parent 45695 is gone (now 1) correlation_id=…`.

**Screenshot provenance correction** (the first version of this file mis-bound
the pixels to a sha/pid pair; corrected after reading the images themselves):

| Screenshot | Build badge visible | Daemon pid visible | Session |
|---|---|---|---|
| `01-window-diagnostics-running.png` | `Build: 0.1.0 (3b289f0)` | `pid 40847` (RUNNING, heartbeat age 438 ms) | `3b289f0` |
| `02-menubar-tray-icon.png` | no badge visible (menu bar only) | — | unlabelled |
| `03-daemon-stopped-after-kill.png` | `Build: 0.1.0 (dbaaff7)` | `pid 45718` (STOPPED, last heartbeat `2026-12-05T09:03:05Z`) | `dbaaff7` |
| `04-daemon-stopped-final-build.png` | `Build: 0.1.0 (97df127)` | `pid 25067` (STOPPED, reason "process 25067 is not alive; last heartbeat at 2026-12-05T10:13:01Z") | `97df127` (this build) |

So the earlier claim that screenshot 01 showed `dbaaff7` with pid 45718 was
wrong: 01 is from `3b289f0` with pid 40847, and 45718 belongs to the `dbaaff7`
session in screenshot 03. The `45695` pid quoted in the old text is not visible
in any screenshot and is no longer asserted.

**Where the pixels actually live (QA-6).** `evidence_refs` used to point at
`/tmp/maestro-evidence-i0.1-001/*.png`, which vanishes with the temp directory.
Binary PNGs cannot be committed here: `docs/tests/test_doc_encoding.py`
strict-decodes every file under `docs/` (the same reason the icons are generated
and git-ignored). The screenshots are therefore stored as base64 **text** under
`evidence/screenshots/`, with their byte length and SHA-256 in
`evidence/screenshots/manifest.json`, and `scripts/decode_screenshots.py`
rebuilds the PNGs and verifies those hashes:

| Screenshot (committed as `.b64`) | Bytes | SHA-256 |
|---|---|---|
| `01-window-diagnostics-running.png` | 1021049 | `297b33cd9854bc79d3883978f4f743f88a9d79f87b2130c5eecfe4c29c3be2c8` |
| `02-menubar-tray-icon.png` | 54986 | `5c9feecc07ca12ac0f9f4ecd5e212f3b03c00a27c830de43795a0a0e2fa2608d` |
| `03-daemon-stopped-after-kill.png` | 409178 | `3c33243fe7df54d8039246a4a9ba86f6a800dc17bee5ba232bd5c5a6b7dd24cf` |
| `04-daemon-stopped-final-build.png` (final build, window only) | 736074 | `75cb03952bf53e7c7c21c28c48fe00e9e29fb1c317927fcb2eed74f12468b88c` |

Screenshot 04 is a window-region capture; a macOS Automation permission prompt
("WorkBuddy wants to control System Events") overlaps its upper-middle area, so
`started_at_utc`/`last heartbeat` are partly covered on screen — the same values
are quoted from `heartbeat.json` in §4.0 above.
`python3 spikes/i0.1/TASK-I0.1-001/scripts/decode_screenshots.py <dir>` exits 0
and the four decoded files hash to exactly the values above (verified 2026-12-05),
so the committed text is byte-identical to the PNGs the implementer viewed.

NOT verified by the implementer (must be done by the verifier, needs real
mouse/keyboard):

- red button / ⌘W hide-to-tray, tray menu contents and clicks, Show Window,
  Daemon Status navigation, Start Daemon pid change, the three-button quit
  modal and Cancel / Keep running in background / Stop task and quit,
  Scenario Loader file-picker flows, Platform page ↔ ADR comparison.
- Gatekeeper first-launch **click-through** for the ad-hoc signed, un-notarized
  app: `spctl` says `rejected`; the "仍要打开" dialog itself was not clicked.
- `osascript … quit` was blocked by macOS Automation permission (-10004), so no
  clean tray-driven quit was performed by the implementer.

## 5. Failures and recoveries recorded during implementation

| Symptom | Command / evidence | Action |
|---|---|---|
| `cargo build` hung at `Updating crates.io index` (>17 min, orchestrator measurement; reproduced as a 5 min stall here) | `cargo build` with no env vars | documented + exported `CARGO_SOURCE_CRATES_IO_REPLACE_WITH=rsproxy-sparse` and `CARGO_SOURCE_RSPROXY_SPARSE_REGISTRY="sparse+https://rsproxy.cn/index/"`; no global config written |
| Some crates absent from the local cache while the mirror download stalled | `cargo fetch --offline` → `failed to download bumpalo v3.20.4 / brotli v9.1.5` | the two local cache dirs (`index.crates.io-*`, `rsproxy.cn-*`) were unioned; all later builds used `CARGO_NET_OFFLINE=true` |
| `tauri build` failed: ``resource path `../client-scenario.yaml` doesn't exist`` | first build, before fixtures existed | created `client-scenario.yaml`, `fixtures/manifests/*`, `adr/*`, then rebuilt (exit 0) |
| `tests/test_doc_encoding.py` failed on binary icons | `AssertionError: not UTF-8: …/src-tauri/icons/icon.png` | icons are generated by `scripts/generate-icons.py` and git-ignored (`pnpm build` and now `pnpm test:rust` run `pnpm icons`); no binary is committed |
| Zombie daemon shown as `UNKNOWN` after Kill Daemon | real window screenshot 03 | fixed by reaping in `daemon::status` (`dbaaff7`) |
| `shasum: No such file` inside `install.sh` | `/usr/sbin/shasum` does not exist on this host | switched to `/usr/bin/shasum` |
| `spctl` not found at `/usr/bin/spctl` (macOS ships it in `/usr/sbin`) | install.sh printed `<path>: No such file or directory` | install.sh resolves `spctl` via `command -v` and falls back to `/usr/sbin/spctl` |
| `pnpm test:rust` exited 101 on a clean clone | `generate_context!` needs git-ignored icons | `test:rust` now runs `pnpm icons` first (F-6), verified with `src-tauri/icons` removed |
| Signature evidence contradicted the artifact | `codesign -dvvv` on the installed bundle shows `flags=0x2(adhoc)`, `spctl` says `rejected` | evidence, ADR and matrix corrected (F-1); install.sh now prints both after every install |

## 6. Repository test suites (cwd = `<repo>/docs`, `python3 tests/<name>.py`)

| Suite | Exit (this dev tree) | Note |
|---|---|---|
| test_task_readiness | 0 | |
| test_document_contracts | 1 | walks `node_modules/**/*.md` in a dev tree; 0 in a pristine tree |
| test_doc_encoding | 1 | walks binary icons / `target/` in a dev tree; 0 in a pristine tree |
| test_client_validation_contracts | 0 | |
| test_agent_orchestration_contracts | 0 | |
| test_main_branch_claim_protocol | 0 | |
| test_i0_1_evidence | 1 | expected at single-task stage: needs all seven I0.1 tasks |

Artifact-induced failures (`node_modules/`, `dist/`, `src-tauri/target/`,
`src-tauri/icons/` present but git-ignored) are listed separately from real
failures; no repository test was modified and no other task's evidence dir was
touched.

## 7. Limitations

1. Independent client verification has **not** run: every client scenario is
   `NOT_TESTED`; this package cannot and does not claim PASS.
2. Intel x86_64 only; Apple Silicon and multi-OS are `NOT_TESTED`.
3. ad-hoc signed, not notarized, **with the runtime flag**
   (`flags=0x10002(adhoc,runtime)`, identical on build output and installed
   bundle); `spctl` verdict is `rejected` (exit 3), so the first launch requires
   an explicit user allow (系统设置 → 隐私与安全性, or right-click → 打开). The
   implementer launched the un-quarantined local build with `open`; the Gatekeeper
   click-through itself is `NOT_TESTED`.
4. No auto-update; `~/Applications` install only (not a system-level install).
5. Tray/Quit automation needs Accessibility permission, which is not granted;
   the client gate must be executed by a human with real mouse/keyboard.
6. Only the Diagnostics page was visually inspected by the implementer; the
   Scenario Loader, Platform page and Evidence bundle panel are covered by unit
   tests and are part of the client gate.
7. Icons are generated, not committed, because the repository requires every
   file under `docs/` to be strict UTF-8 (`tests/test_doc_encoding.py`).
8. cargo needs the rsproxy source-replacement env vars (or a warm cache with
   `CARGO_NET_OFFLINE=true`); this is a host prerequisite, not a code property.
9. The daemon identity check reads `ps -o etime=,command=`; in a sandbox that
   denies `ps` the probe returns nothing and the harness refuses to adopt or
   signal an unmanaged pid (safe degradation, never a blind signal).

## 8. Conclusion

The Harness builds, installs and runs as a real ad-hoc signed macOS app with a
live daemon child, and its automated gates are green. Client-level AC-01..04
remain `NOT_TESTED` until an independent verifier executes
`client-scenario.yaml` on this OS; nothing in this package should be read as a
client PASS. Its signature and Gatekeeper verdict are now measured on the
installed bundle and printed by `install.sh`, so evidence cannot silently drift
from the artifact again.

## 9. Changes since `5df24be` (fix round 2)

| Finding | Severity | Fix |
|---|---|---|
| F-1 signature evidence was factually wrong (`hardened_runtime: true`, `flags=0x10002(adhoc,runtime)`) | MAJOR | rebuilt + reinstalled, measured `codesign -dvvv` (`flags=0x2(adhoc)`) and `spctl` (`rejected`) **on the installed bundle**; corrected `environment.json`, ADR §4/§5/§6/§7 and `platform-behavior-matrix.yaml`; `install.sh` now prints `codesign_flags`, `spctl_verdict`, `spctl` exit code and the exact first-launch requirement after every install |
| F-2 harness marked its own ACs PASS | MAJOR | `OutcomeStatus` is now `HARNESS_OBSERVED / NEEDS_HUMAN / FAIL / BLOCKED` — `PASS` is not expressible by a harness adapter; AC-01 fails when no `.app` resolves, AC-02 re-reads the daemon after 1.2 s and fails unless the heartbeat advanced with the same pid; every observation carries `human_checks`; UI renders the two vocabulary items in cyan / dashed amber (never green) with a legend and "not a client PASS" |
| F-3 002..007 had to patch harness source | MAJOR | `src-tauri/src/discovery.rs` scans `<spike-root>/<TASK-ID>/adapter.json` (default `docs/spikes/i0.1`, `MAESTRO_SPIKE_ROOT`, directory picker) and runs only allow-listed operations (`binary_fingerprint`, `read_text_file`) with no shell, path-traversal/argv-metacharacter/shim rejection, 5 s timeout; `src/lib/discovery.ts` validates descriptors before registering; invalid descriptor ⇒ `ADAPTER_UNAVAILABLE`. Test `discovers a NEW task descriptor from a temp dir with zero source edit` |
| F-4 no persisted evidence | MAJOR | `src-tauri/src/evidence.rs` writes `runs/run-<ms>-<pid>.json` under the app data dir and `export_evidence_bundle` writes `run-metadata.json` + copies verifier-selected screenshots/recordings into `<folder>/evidence/`; the UI shows the resulting paths. The harness never captures media itself |
| F-5 signaled a pid read from a file; check-then-spawn race | MAJOR | heartbeat now carries `started_at_ms`; a pid is signalled only via the managed `Child` handle or after `ps`-based pid + start time + argv verification (`REFUSED_TO_SIGNAL` otherwise); `StartLock` (create_new + stale detection incl. pid reuse) covers check-then-spawn |
| F-6 `test:rust` failed on a clean clone | caveat | `test:rust` = `pnpm icons && cargo test`; verified with `src-tauri/icons` removed |

## 10. Changes since `149a7c6` (fix round 3)

| Finding | Severity | Fix |
|---|---|---|
| N-1 the installer printed `spctl` exit 0 because `$?` was read again after `fi` | MAJOR | capture wraps only the `spctl` call (`set +e; out=$(spctl …); rc=$?; set -e`), prints the real code (3), and re-runs `spctl` to fail loudly on a mismatch; environment/result/summary record exit 3 |
| N-2 build artifact ≠ installed artifact; the "factual error" framing was imprecise | MAJOR | measured: `pnpm build` output is `v=20500 flags=0x10002(adhoc,runtime)`; the old `codesign --force --deep --sign -` rewrote it to `v=20400 flags=0x2(adhoc)`. The copy is no longer re-signed, so both artifacts now report the same token/version (and the same binary sha256); the installer fails if they diverge; ADR/environment record the real history |
| N-3 daemon capabilities were PASS on an older binary | MAJOR | re-measured on `97df127` with pids/timestamps in §4.0; kill/reaping and parent-death exit now rest on this build |
| N-4 `bundle_exists_on_disk` did not stat anything | MAJOR | new Rust `stat_path` (+ dependency-free SHA-256) stats the `.app` directory and the executable inside it; the adapter FAILs when either is missing/empty and reports size, mtime and sha256 |
| QA-4 `acceptance_ref` was checked for shape only (`AC-99` passed) | MAJOR | `src/lib/taskRegistry.ts` resolves the task's AC set from `docs/tasks/tasks.yaml` (`<spike-root>/../../tasks/tasks.yaml`, new `read_task_registry` command); `AC_REF_NOT_IN_TASK` and `AC_SET_UNVERIFIED` reject instead of accepting, for manifests and for descriptor `scenario_bindings` |
| QA-5 environment.json had no Host/ACP fields | MAJOR | explicit host block (`product: none (harness foundation)`, `acp_version: not_applicable` + reason naming TASK-I0.1-003/004); the validator requires it |
| QA-6 `evidence_refs` pointed at ephemeral `/tmp` PNGs | MAJOR | screenshots committed as base64 text + `screenshots/manifest.json` (bytes/sha256/source) + `scripts/decode_screenshots.py`; summary states why and that the decoded bytes are sha256-identical |
| QA-7 stale comment (`registerDefaultAdapters`) and an over-claiming discovery.rs header | MAJOR | both corrected; the Rust layer's real (stateless, non-reserving) behaviour is now described instead of the rule being silently dropped |

## 11. Changes since `ba50f11` (fix round 4)

| Finding | Severity | Fix |
|---|---|---|
| CR N-5 the evidence told readers to verify the build with `git diff --stat <sha>..HEAD -- src src-tauri/src`, paths that do not exist in this layout, so the command succeeded vacuously | MINOR | both notes and the summary now use `-- docs/spikes/i0.1/TASK-I0.1-001/src docs/spikes/i0.1/TASK-I0.1-001/src-tauri/src` from the repository root; verified empty for the evidence range and non-empty (8 files) over `97df127..b542feb`, which proves the paths are real |
