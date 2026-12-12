# Windows installer packaging (TASK-I1.1-012 · WP-001)

Reproducible build of the Maestro Windows `.msi` from a pinned git HEAD, **without modifying
any file outside `deploy/`** (no `src-tauri/` edits, no `tauri.conf.json` edits — bundle fields
are layered through `tauri build --config`).

## Files

| File | Purpose |
|---|---|
| `build-installer.ps1` | Full pipeline: MSVC env → front-end build → `tauri build --bundles msi` → copy + SHA256. |
| `tauri.bundle.override.json` | Bundle override deep-merged over `src-tauri/desktop/tauri.conf.json` via `--config`. |
| `smoke-install.ps1` | Silent install + first-launch + per-user data-dir layout checks (WP-002). |
| `smoke-uninstall.ps1` | Uninstall + residual-policy checks (WP-002). |
| `dist/` | Default output dir for the copied `.msi` + `.sha256` sidecar (git-ignored). |

## Prerequisites

The build chain has been proven end-to-end on this machine by TASK-I1.1-002 / TASK-I1.1-017
(a real MSI was installed and uninstalled there). Requirements:

- **Node ≥ 22 + pnpm** — front-end workspace build (`src/package.json`). The Tauri CLI is the
  local devDependency `@tauri-apps/cli@^2.13.0` in `src/`; there is **no** global `tauri` and no
  `cargo install tauri-cli` is needed. Invoke it as `pnpm --dir src exec tauri …`.
- **Rust (cargo/rustc)** with host target `windows-msvc`.
- **MSVC Build Tools 2022 (C++ workload)** — provides `link.exe`. `build-installer.ps1` imports
  `vcvars64.bat` automatically; the default path is the VS 2022 BuildTools location. Override with
  `-VcvarsPath` if yours differs.
- **WebView2 Runtime** — present on Windows 11; the MSI also references the bootstrapper cached
  under `%LOCALAPPDATA%\tauri`.
- **WiX 3.14.1** (candle/light) and **NSIS** — Tauri auto-fetches these into
  `%LOCALAPPDATA%\tauri` on first bundle; already cached here.

On dev-machine-b the node/pnpm/cargo binaries are **not** in a fresh shell's PATH. Either run from
a Developer Prompt, or let the script auto-prepend the documented locations (`C:\Users\xuesh\nodejs`,
`C:\Users\xuesh\.cargo\bin`), or pass them via `-ToolchainPaths`.

## How to run

From the repository root:

```powershell
# Full clean build from current HEAD -> deploy/windows/dist/<name>.msi (+ .sha256)
powershell -ExecutionPolicy Bypass -File deploy/windows/build-installer.ps1

# Build into a custom output directory
powershell -ExecutionPolicy Bypass -File deploy/windows/build-installer.ps1 -OutDir D:\artifacts

# Reuse an already-built front-end (faster, still re-bundles the MSI)
powershell -ExecutionPolicy Bypass -File deploy/windows/build-installer.ps1 -SkipFrontend
```

The script **fails loudly** (`$ErrorActionPreference = 'Stop'` + explicit exit-code checks) on any
missing tool, `pnpm`/`cargo`/`tauri` error, or absent MSI, and prints the produced MSI's absolute
path, size and SHA256 on success.

## Reproducing from a given SHA

`build-installer.ps1` resolves the source with `git rev-parse HEAD` and pins every step to it; the
release exe embeds the same SHA (via `src-tauri/desktop/build.rs`), so the build identity is
recoverable from the artifact. To reproduce a specific installer:

```bash
git -C <worktree> checkout <target-sha>
powershell -ExecutionPolicy Bypass -File deploy/windows/build-installer.ps1
```

> Note: `tauri build` patches the exe with bundle-type information ("Patching … msi"), so the
> **installed** exe hash differs from the **built** exe hash. Track the MSI SHA256 as the installer
> identity and the build-time exe SHA (== HEAD) separately — see `docs/17_ADR架构决策与待决事项.md`.

## C:/D: placement notes

- The repository/worktree may live on `D:` (here `D:\dev\maestro-wt\TASK-I1.1-012`) while the
  toolchain and Tauri caches live on `C:` (`C:\Users\xuesh\.cargo\bin`, `C:\Users\xuesh\nodejs`,
  `%LOCALAPPDATA%\tauri`). This is fine: cargo/rustc resolve absolute paths across drives. Only the
  Tauri MSI output path must stay on the same drive as its `target/` (it does — inside the worktree).
- The installed app writes user data to `%LOCALAPPDATA%\local.maestro.desktop\` on the **system
  drive (C:)** regardless of where the repo lives — that location is OS-defined, see
  `docs/quick-start.md`.

## About `tauri.bundle.override.json`

It is intentionally **minimal**. The base `src-tauri/desktop/tauri.conf.json` already sets
`productName = "Maestro Desktop Client"`, `version = "0.1.0"`, `identifier = local.maestro.desktop`
and `bundle.targets = "msi"`, which are exactly the values TASK-I1.1-012 needs. The override exists
only as the documented injection point (`--config` is how bundle fields may be tuned **without**
editing `tauri.conf.json`, which is outside 012's write scope) and reaffirms
`bundle.active = true` / `bundle.targets = ["msi"]`. If a future run needs per-user vs per-machine
installMode or a pinned WiX upgrade code, it is added here — never in the crate config.

## Platform scope

- **Windows x64** — supported and built here.
- **macOS / Linux bundling** — **NOT_TESTED** (no macOS/Linux host on dev-machine-b). No
  `deploy/macos` or `deploy/linux` path is introduced by 012. `tauri build` is invoked with
  `--bundles msi`, so no other bundle is produced.
