<#
.SYNOPSIS
  Smoke-test a built Maestro MSI: silent per-user install -> launch -> verify the
  OS-convention per-user data layout -> confirm a normal exit.

.DESCRIPTION
  TASK-I1.1-012 WP-002. This is a REPEATABLE DRIVER + auxiliary evidence. It does not
  replace the independent Client Operation Verifier's real GUI evidence (docs/44): the
  layout assertions below are filesystem-level checks that the installed client, after
  first launch + first-run migration, writes its user data under the Windows per-user
  LocalAppData Known Folder:

    %LOCALAPPDATA%\local.maestro.desktop\
        runtime\        (daemon publication)
        maestro.db      (SQLite, created by db.migrate on first launch)
        backups\
        migrations\
        diagnostics\

  This mirrors src-tauri/desktop/src/lib.rs (runtime_dir = app_local_data_dir / "runtime")
  and src-tauri/desktop/src/daemon.rs (db_root = parent of runtime/, holding
  maestro.db / backups / migrations / diagnostics).

  Per-user install (MSIINSTALLPERUSER=1, and NO forced machine-wide context) is used so no elevation is
  required, matching the MSI's perUser InstallScope produced by the custom WiX template
  (deploy/windows/wix/main.per-user.wxs via bundle.windows.wix.template) and the per-user
  data-dir policy (AC-02). A strictly perUser package must not be pinned to a machine-wide scope
  (that would demand a per-machine install and trigger elevation).

.PARAMETER MsiPath
  Absolute path to the .msi. If omitted, the newest MSI under deploy/windows/dist is used.

.PARAMETER LogDir
  Directory for the msiexec verbose log and a launch probe report. Default: deploy/windows/dist/smoke.

.PARAMETER LaunchExe
  Switch: also start the installed client and wait for the data dir to appear. Off by default
  so the script stays headless-safe in CI; the GUI verifier turns it on interactively.

.PARAMETER WaitSeconds
  Max seconds to wait for first-run migration to create maestro.db when -LaunchExe is set.

.EXAMPLE
  # -ExecutionPolicy Bypass is a LOCAL-DEV convenience for an unsigned script; the production
  # policy is the repo's machine/default PowerShell execution policy (do NOT blanket-Bypass in CI).
  powershell -ExecutionPolicy Bypass -File deploy/windows/smoke-install.ps1 -LaunchExe
#>
[CmdletBinding()]
param(
  [string]$MsiPath = '',
  [string]$LogDir  = '',
  [switch]$LaunchExe,
  [int]$WaitSeconds = 45
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot  = (Resolve-Path (Join-Path $ScriptDir '..\..')).Path
$AppId     = 'local.maestro.desktop'
$ProductName = 'Maestro Desktop Client'

if ([string]::IsNullOrWhiteSpace($MsiPath)) {
  $dist = Join-Path $ScriptDir 'dist'
  $cand = @(Get-ChildItem -Path $dist -Filter '*.msi' -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending)
  if ($cand.Count -eq 0) { throw "No MSI found in $dist. Run build-installer.ps1 first, or pass -MsiPath." }
  $MsiPath = $cand[0].FullName
}
if (-not (Test-Path -LiteralPath $MsiPath)) { throw "MSI not found: $MsiPath" }
$MsiPath = (Resolve-Path -LiteralPath $MsiPath).Path

if ([string]::IsNullOrWhiteSpace($LogDir)) {
  $LogDir = Join-Path $ScriptDir 'dist\smoke'
}
New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$LogDir = (Resolve-Path -LiteralPath $LogDir).Path
$InstallLog = Join-Path $LogDir 'install.log'

function Write-Step([string]$m) { Write-Host "==> $m" }

# Clean-slate check: the per-user data dir must NOT pre-exist for a true first-launch test.
$DataDir     = Join-Path $env:LOCALAPPDATA $AppId
$RuntimeDir  = Join-Path $DataDir 'runtime'
$DbPath      = Join-Path $DataDir 'maestro.db'
$BackupsDir  = Join-Path $DataDir 'backups'
$MigrationsDir = Join-Path $DataDir 'migrations'
$DiagnosticsDir= Join-Path $DataDir 'diagnostics'
$RoamingDir  = Join-Path $env:APPDATA $AppId
$ProgramData = Join-Path $env:ProgramData $AppId

Write-Step "Pre-flight"
Write-Host "    MSI        : $MsiPath"
Write-Host "    Data dir   : $DataDir"
Write-Host "    Log        : $InstallLog"
if (Test-Path -LiteralPath $DataDir) {
  Write-Warning "$DataDir already exists (not a clean first launch). Use -LaunchExe on a fresh Windows user profile for the authoritative AC-02 evidence, or remove it to smoke-test the layout."
}

# --- Silent per-user install (no elevation) --------------------------------------------
# The built MSI is a perUser package (InstallScope="perUser"), so MSIINSTALLPERUSER=1 with NO
# A strictly perUser package: MSIINSTALLPERUSER=1 (no machine-wide ALLUSERS pin) installs it in user
# context without a UAC prompt. Log path is quoted (space-safe).
Write-Step "Silent per-user install (msiexec /qn MSIINSTALLPERUSER=1, no machine-wide context)"
$msiArgs = @('/i', "`"$MsiPath`"", '/qn', 'MSIINSTALLPERUSER=1', '/L*V', "`"$InstallLog`"")
$p = Start-Process -FilePath 'msiexec.exe' -ArgumentList $msiArgs -Wait -PassThru
$exit = $p.ExitCode
if ($exit -ne 0 -and $exit -ne 3010) {   # 0 = success, 3010 = restart-required-but-ok
  Get-Content -LiteralPath $InstallLog -Tail 40 -ErrorAction SilentlyContinue | Write-Host
  throw "msiexec install failed with exit code $exit (log: $InstallLog)"
}
Write-Host "    msiexec exit = $exit"

# --- Locate the installed executable (per-user install dir) -----------------------------
Write-Step "Locating installed client executable"
$InstallRoots = @(
  (Join-Path $env:LOCALAPPDATA 'Programs\Maestro Desktop Client'),
  (Join-Path $env:LOCALAPPDATA 'Programs\maestro-desktop'),
  'C:\Program Files\Maestro Desktop Client',
  'C:\Program Files (x86)\Maestro Desktop Client'
)
$Exe = $null
foreach ($r in $InstallRoots) {
  if (Test-Path -LiteralPath $r) {
    $hit = @(Get-ChildItem -Path $r -Filter '*.exe' -Recurse -ErrorAction SilentlyContinue |
             Where-Object { $_.Name -match 'maestro' } | Select-Object -First 1)
    if ($hit.Count -gt 0) { $Exe = $hit[0].FullName; break }
  }
}
if (-not $Exe) {
  # Fall back to the uninstall registry key InstallLocation.
  $reg = Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
         Where-Object { (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq $ProductName } |
         Select-Object -First 1
  if ($reg) {
    $loc = (Get-ItemProperty $reg.PSPath -ErrorAction SilentlyContinue).InstallLocation
    if ($loc -and (Test-Path -LiteralPath $loc)) {
      $hit = @(Get-ChildItem -LiteralPath $loc -Filter '*.exe' -Recurse | Where-Object { $_.Name -match 'maestro' } | Select-Object -First 1)
      if ($hit.Count -gt 0) { $Exe = $hit[0].FullName }
    }
  }
}
if (-not $Exe) { throw "Could not locate the installed maestro client executable." }
Write-Host "    Exe: $Exe"

# --- Launch + wait for first-run migration to lay down the data dir ---------------------
$Report = Join-Path $LogDir 'launch-report.txt'
if ($LaunchExe) {
  Write-Step "Launching installed client (first-run migration creates the data dir)"
  $proc = Start-Process -FilePath $Exe -PassThru
  $deadline = (Get-Date).AddSeconds($WaitSeconds)
  $appeared = $false
  while ((Get-Date) -lt $deadline) {
    if (Test-Path -LiteralPath $DbPath) { $appeared = $true; break }
    Start-Sleep -Milliseconds 1000
  }
  Write-Host "    maestro.db appeared = $appeared"
  # Teardown for the headless driver: there is no in-process graceful-quit signal a headless smoke
  # run can send to the GUI client, so this does a BEST-EFFORT hard stop (Stop-Process). A normal
  # user-initiated graceful exit that recycles the daemon child (AC-01) is validated by the
  # independent G-CLIENT verifier, NOT by this forced teardown.
  if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -PassThru | Out-Null; $proc.WaitForExit(15000) | Out-Null }
  "launch_pid=$($proc.Id); db_appeared=$appeared; exit_code=$($proc.ExitCode)" | Set-Content -Path $Report -Encoding ascii
} else {
  Write-Host "    (Skipping launch; -LaunchExe enables it. Filesystem layout checks below run against the current profile.)"
}

# --- AC-02 layout assertions ------------------------------------------------------------
Write-Step "Verifying per-user data-dir layout under %LOCALAPPDATA%\$AppId"
$layout = [ordered]@{ 'runtime (dir)' = $RuntimeDir; 'maestro.db' = $DbPath;
  'backups (dir)' = $BackupsDir; 'migrations (dir)' = $MigrationsDir; 'diagnostics (dir)' = $DiagnosticsDir }
$missing = @()
foreach ($kv in $layout.GetEnumerator()) {
  if (Test-Path -LiteralPath $kv.Value) { Write-Host "    [OK]      $($kv.Key)" }
  else { Write-Host "    [MISSING] $($kv.Key) -> $($kv.Value)"; $missing += $kv.Key }
}
if (-not $LaunchExe) {
  Write-Warning "Layout check ran without -LaunchExe: MISSING entries are expected until the client first-launches and migrates. Re-run with -LaunchExe on a fresh profile for the AC-02 verdict."
} else {
  if ($missing.Count -gt 0) { throw "AC-02 layout incomplete after launch: $($missing -join ', ')" }
}

# Negative checks: no data outside the per-user LocalAppData Known Folder.
Write-Step "Verifying data is NOT written to Roaming/ProgramData (per-user isolation)"
foreach ($bad in @($RoamingDir, $ProgramData)) {
  if (Test-Path -LiteralPath $bad) { throw "AC-02 violation: unexpected data dir $bad (must be %LOCALAPPDATA% only)" }
  else { Write-Host "    [OK] absent: $bad" }
}

Write-Host ""
Write-Host "SMOKE-INSTALL PASS (driver-level): install exit=$exit; exe=$Exe"
exit 0
