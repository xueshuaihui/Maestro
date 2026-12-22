# Windows installer packaging (TASK-I1.1-012 · WP-001)

Reproducible build of the Maestro Windows `.msi` from a pinned git HEAD, **without modifying
any file outside `deploy/`** (no `src-tauri/` edits, no `tauri.conf.json` edits — bundle fields
are layered through `tauri build --config`).

## Files

| File | Purpose |
|---|---|
| `build-installer.ps1` | Full pipeline: MSVC env → front-end build → `tauri build --bundles msi` → copy + SHA256. Auto-reverts the tauri-regenerated tracked files after the bundle step. |
| `tauri.bundle.override.json` | Bundle override deep-merged over `src-tauri/desktop/tauri.conf.json` via `--config`. Points `bundle.windows.wix.template` at the per-user WiX template. |
| `wix/main.per-user.wxs` | Custom WiX template (copy of tauri's embedded one) that emits a **per-user** MSI (`InstallScope="perUser"`, `%LOCALAPPDATA%\Programs` install root, HKCU registry, impersonated WebView2 action). See below. |
| `smoke-install.ps1` | Silent per-user install + first-launch + per-user data-dir layout checks (WP-002). |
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
a Developer Prompt, or let the script auto-prepend the standard per-user install roots it derives
from the environment (`$env:USERPROFILE\nodejs`, `$env:USERPROFILE\.cargo\bin`, `%APPDATA%\npm`,
and the VS `nodejs` folders), or pass extra locations via `-ToolchainPaths`. vcvars64 is auto-probed
across the VS 2022 BuildTools/Community/Professional/Enterprise roots; override with `-VcvarsPath`.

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

It sets `bundle.active = true`, `bundle.targets = ["msi"]`, and — for the per-user requirement
(AC-02, no admin) — `bundle.windows.wix.template` pointing at `wix/main.per-user.wxs`. The base
`src-tauri/desktop/tauri.conf.json` already sets `productName`, `version`, `identifier` and
`bundle.targets = "msi"`; the override is the only injection point allowed (`--config`) because
editing `tauri.conf.json` is outside 012's write scope.

The override also pins `bundle.windows.wix.version = "0.0.1.1"`. The WiX bundler rejects
non-numeric semver pre-release identifiers in the MSI `ProductVersion` (`optional pre-release
identifier in app version must be numeric-only...`), and the release workflow merges this
committed override as-is. The numeric value maps the app version `0.0.1-beat.1` to a 4-field
Windows Installer version: the trailing numeric pre-release identifier becomes the 4th field
(build metadata dropped; plain `0.0.1` stays `0.0.1`). `build-installer.ps1` re-derives the same
mapping at run time from `tauri.conf.json` (read-only); `tests/test_installer_smoke.py` pins the
committed value against the base app version so a version bump cannot silently drift. The app
version itself (binary / Diagnostics, artifact file names) remains `0.0.1-beat.1`; only the MSI
`ProductVersion` is numeric, which Windows Installer requires for upgrades (`0.0.1.1` >
`0.0.1.0`).

## Why a custom WiX template (per-user install scope)

`@tauri-apps/cli@2.13.0` has **no** per-user/scope knob for the WiX/MSI bundler. Confirmed against
the shipped `config.schema.json`: `WixConfig` has `additionalProperties: false` and exposes no
`installMode` field — the `currentUser | perMachine | both` enum is **NSIS-only** — and tauri's
embedded WiX template hardcodes `InstallScope="perMachine"` (ProgramFiles64 folder → the MSI
requires elevation). Passing `bundle.windows.wix.installMode` is therefore invalid for msi and gets
rejected.

The only supported, in-scope way to produce a **truly per-user** `.msi` without editing `src-tauri/`
is a custom `.wxs` template (`bundle.windows.wix.template`). `wix/main.per-user.wxs` is a faithful
copy of tauri's embedded template with three per-user changes:

1. `<Package InstallScope="perUser">` — no `ALLUSERS=1`; `msiexec /i` installs without UAC.
2. `INSTALLDIR` rooted under `LocalAppDataFolder\Programs` (no Program Files).
3. The deferred WebView2 action carries `Impersonate="yes"` (keeps the install non-elevated).

`build-installer.ps1` resolves the template to an **absolute** path in a generated temp config
(tauri resolves config path values relative to the tauri dir). The per-user result is proven by
opening the built MSI with `WindowsInstaller.Installer` COM: `Property/ALLUSERS` and
`MSIINSTALLPERUSER` are absent and the `Directory` table has a `LocalAppDataFolder` root and **no**
`ProgramFiles*` folder. (The runtime data dir `%LOCALAPPDATA%\local.maestro.desktop` is the Tauri
`app_local_data_dir` and is independent of install scope.)

> Note: `tauri build` regenerates tracked files under `src-tauri/desktop/permissions/autogenerated/`
> (from `build.rs`'s command scan). `build-installer.ps1` reverts them (`git checkout` + `git clean`)
> after each bundle and reports if anything outside `deploy/docs/tests` remains dirty, so scope
> hygiene is enforced by the script itself (MAJ-3).

## Platform scope

- **Windows x64** — supported and built here.
- **macOS / Linux bundling** — **NOT_TESTED** (no macOS/Linux host on dev-machine-b). No
  `deploy/macos` or `deploy/linux` path is introduced by 012. `tauri build` is invoked with
  `--bundles msi`, so no other bundle is produced.
