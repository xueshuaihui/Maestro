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
The NSIS installer is **unsigned**: first launch may show SmartScreen
"Windows protected your PC" → 更多信息 → 仍要运行. This repository contains
**no** SmartScreen/Defender/MOTW bypass; record the dialog and manual clicks
instead. Tauri is configured with `webviewInstallMode: embedBootstrapper`;
WebView2 158.0.4370.61 is already installed on machine B.

`uninstall.ps1` only removes the HKCU Uninstall entry whose `DisplayName` is
`Maestro Spike Harness I0.1-009` and `%LOCALAPPDATA%\Programs\Maestro Spike
Harness I0.1-009`; a mismatched entry makes it exit 3 without deleting.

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
