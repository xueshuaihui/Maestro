<#
.SYNOPSIS
  Reproducibly build the Maestro Windows installer (.msi) from the current git HEAD.

.DESCRIPTION
  TASK-I1.1-012 WP-001. This script produces a real Tauri MSI bundle WITHOUT touching
  any file outside deploy/ (no src-tauri/ edits, no tauri.conf.json edits).

  Pipeline:
    1. Import the MSVC x64 developer environment (vcvars64.bat) into this process so the
       Rust host target `windows-msvc` can link (link.exe).
    2. Resolve the current git HEAD SHA - the build is pinned to it and Tauri's build.rs
       embeds that same SHA into the release exe (build identity).
    3. Build the front-end: `pnpm --dir src install --frozen-lockfile` + `pnpm --dir src run build`.
    4. Bundle the desktop app: `pnpm --dir src exec tauri build --bundles msi --config <override>`
       with TAURI_APP_PATH pointing at src-tauri/desktop (the frozen root workspace keeps the
       app crate there; --config cannot replace that env var, it only layer bundle overrides).
    5. Copy the produced .msi to -OutDir, print its absolute path and its SHA256.

  Idempotent: repeated runs reuse the front-end when -SkipFrontend is set and node_modules/
  dist already exist. The Rust bundle step is incremental via cargo.

  KNOWN GOOD invocation (dev-machine-b, recorded by TASK-I1.1-002/017):
    TAURI_APP_PATH=../src-tauri/desktop pnpm --dir src exec tauri build

.PARAMETER OutDir
  Directory to copy the final .msi and its .sha256 sidecar into. Default: deploy/windows/dist.

.PARAMETER BundleOverride
  JSON deep-merged over src-tauri/desktop/tauri.conf.json by `tauri build --config`.
  Default: deploy/windows/tauri.bundle.override.json. See README for why it is minimal.

.PARAMETER VcvarsPath
  Full path to vcvars64.bat. Auto-detected for VS 2022 BuildTools if omitted.

.PARAMETER ToolchainPaths
  Extra directories to prepend to PATH (node, pnpm, cargo). Used only when the caller's
  shell does not already expose them; harmless if they are already present.

.PARAMETER SkipFrontend
  Skip `pnpm install`/`pnpm build` (reuse existing node_modules + src/dist/web).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File deploy/windows/build-installer.ps1
  powershell -ExecutionPolicy Bypass -File deploy/windows/build-installer.ps1 -OutDir D:\artifacts
#>
[CmdletBinding()]
param(
  [string]$OutDir = '',
  [string]$BundleOverride = '',
  [string]$VcvarsPath = '',
  [string[]]$ToolchainPaths = @(),
  [switch]$SkipFrontend
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# --- Locate the repo root (this script lives at <repo>/deploy/windows/) ---------------
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot  = (Resolve-Path (Join-Path $ScriptDir '..\..')).Path
$SrcDir    = Join-Path $RepoRoot 'src'
$DesktopDir= Join-Path $RepoRoot 'src-tauri\desktop'

if (-not [string]::IsNullOrWhiteSpace($OutDir)) {
  $OutDir = (New-Item -ItemType Directory -Force -Path $OutDir).FullName
} else {
  $OutDir = Join-Path $ScriptDir 'dist'
  New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
  $OutDir = (Resolve-Path $OutDir).Path
}

if ([string]::IsNullOrWhiteSpace($BundleOverride)) {
  $BundleOverride = Join-Path $ScriptDir 'tauri.bundle.override.json'
}
if (-not (Test-Path -LiteralPath $BundleOverride)) {
  throw "Bundle override config not found: $BundleOverride"
}

function Write-Step([string]$msg) { Write-Host "==> $msg" }

# --- Step 0: make sure node / pnpm / cargo are reachable -------------------------------
$Needles = @('node','pnpm','cargo')
$Missing = $Needles | Where-Object { -not (Get-Command $_ -ErrorAction SilentlyContinue) }
$Candidates = @(
  'C:\Users\xuesh\nodejs',
  'C:\Users\xuesh\.cargo\bin'
) + $ToolchainPaths
if ($Missing) {
  foreach ($dir in $Candidates) {
    if (Test-Path -LiteralPath $dir) { $env:PATH = "$dir;$env:PATH" }
  }
}
$StillMissing = $Needles | Where-Object { -not (Get-Command $_ -ErrorAction SilentlyContinue) }
if ($StillMissing) {
  throw "Required tool(s) not on PATH: $($StillMissing -join ', '). Install/locate node, pnpm and cargo, or pass -ToolchainPaths."
}

# --- Step 1: import MSVC x64 developer environment (link.exe for windows-msvc) ---------
if ([string]::IsNullOrWhiteSpace($VcvarsPath)) {
  $VcvarsPath = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat'
}
if (-not (Test-Path -LiteralPath $VcvarsPath)) {
  throw "vcvars64.bat not found at '$VcvarsPath'. Install VS 2022 Build Tools (C++ workload) or pass -VcvarsPath."
}
Write-Step "Importing MSVC environment from vcvars64.bat"
cmd /c "`"$VcvarsPath`" >nul 2>&1 && set" | ForEach-Object {
  if ($_ -match '^(.*?)=(.*)$') { Set-Item -Path "env:$($matches[1])" -Value $matches[2] }
}
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
  throw "link.exe still unavailable after vcvars import; MSVC toolchain not set up correctly."
}

# --- Step 2: pin the build to the current git HEAD -------------------------------------
Write-Step "Resolving build source = current git HEAD"
$HeadSha = (& git -C $RepoRoot rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $HeadSha -notmatch '^[0-9a-f]{40}$') {
  throw "Could not resolve git HEAD (got '$HeadSha', exit $LASTEXITCODE). Build must run inside the git worktree."
}
Write-Host "    HEAD SHA = $HeadSha"
$ShortSha = $HeadSha.Substring(0,7)

# --- Step 3: build the front-end --------------------------------------------------------
if ($SkipFrontend) {
  if (-not (Test-Path (Join-Path $SrcDir 'node_modules')) -or -not (Test-Path (Join-Path $SrcDir 'dist\web'))) {
    throw "-SkipFrontend requested but node_modules or src/dist/web is missing; run without it first."
  }
  Write-Step "Skipping front-end build (-SkipFrontend); reusing src/node_modules and src/dist/web"
} else {
  Write-Step "pnpm --dir src install --frozen-lockfile"
  & pnpm --dir $SrcDir install --frozen-lockfile
  if ($LASTEXITCODE -ne 0) { throw "pnpm install failed (exit $LASTEXITCODE)." }

  Write-Step "pnpm --dir src run build"
  & pnpm --dir $SrcDir run build
  if ($LASTEXITCODE -ne 0) { throw "Front-end build failed (exit $LASTEXITCODE)." }
}

# --- Step 4: bundle the desktop app into an MSI ----------------------------------------
# TAURI_APP_PATH is required (frozen root workspace keeps the app crate in src-tauri/desktop).
# --config deep-merges deploy/windows/tauri.bundle.override.json over the (unmodified)
# src-tauri/desktop/tauri.conf.json; the bundle target stays 'msi'.
Write-Step "tauri build --bundles msi (config override: $BundleOverride)"
$env:TAURI_APP_PATH = $DesktopDir
$prevLoc = Get-Location
try {
  Set-Location $RepoRoot
  & pnpm --dir $SrcDir exec tauri build --bundles msi --config $BundleOverride
  $buildExit = $LASTEXITCODE
} finally {
  Set-Location $prevLoc
}
if ($buildExit -ne 0) { throw "tauri build failed (exit $buildExit)." }

# --- Step 5: locate the .msi, copy to OutDir, print path + SHA256 -----------------------
$BundleMsiDir = Join-Path $DesktopDir 'target\release\bundle\msi'
$MsxCandidates = @(Get-ChildItem -Path $BundleMsiDir -Filter '*.msi' -ErrorAction SilentlyContinue)
if ($MsxCandidates.Count -eq 0) {
  throw "No .msi produced under $BundleMsiDir. tauri build reported success but the bundle is missing."
}
$SourceMsi = $MsxCandidates | Sort-Object LastWriteTime -Descending | Select-Object -First 1

$TargetName = "maestro-desktop-client_0.1.0_${ShortSha}_x64_en-US.msi"
$TargetMsi  = Join-Path $OutDir $TargetName
Copy-Item -LiteralPath $SourceMsi.FullName -Destination $TargetMsi -Force

$Hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $TargetMsi).Hash.ToLower()
$HashSidecar = "$TargetMsi.sha256"
"$($Hash)  $TargetName" | Set-Content -Path $HashSidecar -Encoding ascii -NoNewline
$CopyHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $SourceMsi.FullName).Hash.ToLower()

Write-Host ""
Write-Host "BUILD COMPLETE"
Write-Host "    HEAD SHA       : $HeadSha"
Write-Host "    Source MSI     : $($SourceMsi.FullName)"
Write-Host "    Bundled MSI    : $TargetMsi"
Write-Host "    MSI size (B)   : $((Get-Item -LiteralPath $TargetMsi).Length)"
Write-Host "    MSI SHA256(src): $CopyHash"
Write-Host "    MSI SHA256(out): $Hash"
Write-Host "    Sidecar        : $HashSidecar"
if ($CopyHash -ne $Hash) { throw "Copy integrity check failed: source and output hashes differ." }
Write-Host "    Integrity      : OK (copy matches source)"
exit 0
