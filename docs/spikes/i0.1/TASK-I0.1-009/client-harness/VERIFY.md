# Client Harness — VERIFY (TASK-I0.1-009)

Entry point of the real-client gate: `spikes/i0.1/TASK-I0.1-009/client-harness/`.
The Tauri project lives here; `spikes/i0.1/TASK-I0.1-009/client-scenario.yaml`
holds the four frozen GUI scenarios (`CLIENT-TASK-I0.1-009-01..04`).

## Roles

| Step | Who may perform it |
|---|---|
| build / `install.ps1 -DryRun` / Rust+TS unit tests | implementer (not client evidence) |
| `CLIENT-TASK-I0.1-009-01..04` | **independent `client_operation_verifier` only** |
| macOS end-to-end regression | machine A Orchestrator dispatches its own verifier on this PR head SHA |
| ADR-009 sign-off | Tech Lead (this task never self-signs) |

Implementer self-tests are `NOT_TESTED` for the client gate (DOC-044 §7-8).
No macOS result may be inferred on machine B: if no
`evidence/macos-regression/<run-id>/index.json` exists, the status is
`UNSUPPORTED` with the machine-A dispatcher path, never PASS.

## Windows build / install / uninstall

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_DIST_SERVER=https://rsproxy.cn RUSTUP_UPDATE_ROOT=https://rsproxy.cn/rustup
cd docs
pnpm --dir spikes/i0.1/TASK-I0.1-009 install
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc
pnpm --dir spikes/i0.1/TASK-I0.1-009 build:win
powershell -NoProfile -ExecutionPolicy Bypass -File spikes/i0.1/TASK-I0.1-009/client-harness/install.ps1 -DryRun
powershell -NoProfile -ExecutionPolicy Bypass -File spikes/i0.1/TASK-I0.1-009/client-harness/install.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File spikes/i0.1/TASK-I0.1-009/client-harness/uninstall.ps1
```

`install.ps1` prints `installed:`, `bundle_id: com.maestro.spike.i0.1-009`,
`sha256(installer)=` and `build_fingerprint:`; the latter is printed by the
installed executable itself and must match the About panel and PR head SHA.
`build.rs` resolves the real gitdir (following the root `.git` `gitdir:` pointer
of this linked worktree) and watches that HEAD, its resolved loose ref (an
attached HEAD file does not change on commit) and `packed-refs`; it reads HEAD
directly (loose ref or packed ref) and fails the build if the object id is
empty, all zeros or otherwise invalid. `git rev-parse HEAD` is only a fallback.
This keeps `--print-build-info`'s `git_sha` equal to the commit actually built,
which AC-04 requires.

The NSIS installer is **unsigned**: first launch may show SmartScreen
"Windows protected your PC" → 更多信息 → 仍要运行. This repository contains
**no** SmartScreen/Defender/MOTW bypass; record the dialog and manual clicks
instead. Tauri is configured with `webviewInstallMode: embedBootstrapper`;
WebView2 158.0.4370.61 is already installed on machine B.

The NSIS per-user root is `%LOCALAPPDATA%\Maestro Spike Harness I0.1-009`
(**no** `Programs\` layer): Tauri's generated `installer.nsi` runs
`StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"` for
`bundle.windows.nsis.installMode=currentUser`. `install.ps1` treats that path as
authoritative and cross-checks it against the HKCU `InstallLocation`;
`%LOCALAPPDATA%\Programs\<ProductName>` stays only as a legacy *candidate*, and
every candidate is built by joining a fixed base with the product name — never
from argv — so no arbitrary directory can become a deletion target.

`uninstall.ps1` only removes the HKCU Uninstall entry whose `DisplayName` is
`Maestro Spike Harness I0.1-009` and whose `InstallLocation` resolves to one of
those whitelisted roots; a mismatched entry makes it exit 3 without deleting.
NSIS writes registry strings quoted (`"$INSTDIR"`), so `InstallLocation` and
`UninstallString` are normalised (surrounding double quotes/whitespace stripped)
and every `GetFullPath` call is guarded — an unparsable value is a logged
non-match, never a crash. `UninstallString` is parsed with a quote-aware regex
(the `"([^"]+\.exe)"` group), so the executable path containing spaces is never
truncated at `...\Maestro`. The NSIS uninstaller deletes its own registry key,
so the key is re-checked before removal and the whole flow still exits 0.
Exit codes are emitted through a `Fail` helper, so the documented codes
(1/2/3/4 for install, 2/3 for uninstall) are really reachable.
`-DryRun` prints the parsed command and planned removals;
`-SelfTest` asserts four guards (quoted `UninstallString` parsed intact, quoted
`InstallLocation` normalised to the real root, authoritative root has no
`Programs\` layer, outside/sibling paths refused) without touching the
registry, the filesystem or process list. The real uninstall was **not** run
by the implementer; it stays in the independent verifier's scenario 01/04
cleanup.

## Provenance baseline (N-2)

The single authoritative baseline is
`e48b655d0e1896ac1a230d44e3c332c6b0d24a1d`, returned at runtime by
`porting.rs::BASELINE_COMMIT`. It is the pre-harness `main` HEAD: the merge
commit of PR #16, which finalizes the claim/spec state of the TASK-I0.1-009
cross-platform task introduced by D-14. The provenance card compares *this*
commit's `TASK-I0.1-001/` tree with the current tree, so
`spikes/i0.1/TASK-I0.1-009/client-scenario.yaml` (byte-identical to
`client-harness/client-scenario.yaml`), the Rust test and this document all
quote the runtime value. A unit test asserts both manifests hash to the same
SHA-256 and that the root manifest never mentions an older baseline, so the two
copies cannot silently diverge again.

## Platform notes (CR nits)

- Windows app data uses the standard `APPDATA`; `FAPPDATA` was a non-standard
  variable and has been removed from `platform.rs`.
- `explorer.exe /select,` returns 1 when forwarding to an already-running
  shell instance; exit codes 0 and 1 are accepted as benign, while the actual
  GUI reveal remains `NOT_TESTED` in `adr/platform-behavior-matrix-windows.yaml`.
- The Windows parent watchdog checks numeric PID liveness only. PID reuse is
  explicitly `UNSUPPORTED` (`parent_watchdog_pid_reuse`) in that matrix; no
  identity guarantee is claimed.
- The daemon exits by design when its parent is gone, so it needs a launcher
  that outlives the app (Explorer / Start Menu / a terminal). If the app was
  started by a one-shot launcher (e.g. `powershell -Command "Start-Process …"`
  that already returned), `parent_watchdog` reports `state=PARENT_GONE` with
  that explanation instead of a bare FAIL, and a start that dies before its
  first heartbeat reports `DAEMON_EXITED_EARLY: pid …, exit code …, harness.log`.
  This is an environment caveat, not a product failure: launch from the Start
  Menu and `Start Daemon` reaches RUNNING with a live heartbeat.
- WebView2 read-only workaround when the host restricts the renderer sandbox:
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--no-sandbox` may be used **only** as a
  diagnostic launch flag for the verifier on that host. It is not a product
  default and nothing in the build or installer weakens the WebView2 sandbox.

## macOS path (preserved)

`install.sh` is copied verbatim from TASK-I0.1-001 apart from a platform guard:
on Windows it exits 2 with `macOS-only installer — use install.ps1`.
On macOS use `bash install.sh` / `bash uninstall.sh` exactly as in 001.

## Gate

Independent verifier follows `../client-scenario.yaml`, captures screenshots /
recording, sanitized logs with `correlation_id`, and exports the evidence
bundle via the Scenario Loader GUI. Check binding with the Platform page's
"Client Gate binding" card before export; MISMATCH invalidates the evidence.
Any fix creates a new head SHA and requires re-running the full required vector.
