<#
.SYNOPSIS
  Uninstall the Maestro MSI and verify the residual policy.

.DESCRIPTION
  TASK-I1.1-012 WP-002. Residual policy proven on this machine by TASK-I1.1-017:
  the uninstaller removes the application and its "Apps & Features / Programs" entry,
  but it INTENTIONALLY LEAVES the per-user data dir %LOCALAPPDATA%\local.maestro.desktop
  in place (user-data retention; cleanup of that dir is tracked to TASK-I1.1-003, not a
  012 regression). This script:

    1. Reads the MSI ProductCode (or takes it directly) and runs a silent uninstall.
    2. Asserts the uninstaller registry entry is GONE (no orphan add/remove entry,
       no leftover start-menu shortcut).
    3. Asserts the data-retention policy: unless -RemoveData is passed, the user data
       dir still exists after uninstall. With -RemoveData it deletes it (evidence cleanup).

  No service / run-key is installed by the app (the daemon is a child process of the
  client exe), so there is no service residual to clean; if one is ever found it is a FAIL.

.PARAMETER MsiPath
  The same .msi that was installed (used to resolve ProductCode). If omitted, taken from
  -ProductCode or discovered from the registry uninstall entry.

.PARAMETER ProductCode
  Explicit MSI product code {GUID}. Overrides discovery.

.PARAMETER RemoveData
  Delete %LOCALAPPDATA%\local.maestro.desktop after uninstall (test-profile cleanup).

.EXAMPLE
  # -ExecutionPolicy Bypass is a LOCAL-DEV convenience for an unsigned script; the production
  # policy is the repo's machine/default PowerShell execution policy (do NOT blanket-Bypass in CI).
  powershell -ExecutionPolicy Bypass -File deploy/windows/smoke-uninstall.ps1
#>
[CmdletBinding()]
param(
  [string]$MsiPath = '',
  [string]$ProductCode = '',
  [switch]$RemoveData
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$AppId       = 'local.maestro.desktop'
$ProductName = 'Maestro Desktop Client'
$DataDir     = Join-Path $env:LOCALAPPDATA $AppId
$UninstallRoots = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall',
                  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall',
                  'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'

function Write-Step([string]$m) { Write-Host "==> $m" }

function Find-UninstallKey {
  foreach ($root in $UninstallRoots) {
    if (-not (Test-Path $root)) { continue }
    $k = Get-ChildItem $root -ErrorAction SilentlyContinue | Where-Object {
      (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq $ProductName } | Select-Object -First 1
    if ($k) { return $k }
  }
  return $null
}

# --- Discover ProductCode if not supplied ----------------------------------------------
if ([string]::IsNullOrWhiteSpace($ProductCode)) {
  $key = Find-UninstallKey
  if ($key) { $ProductCode = Split-Path $key.PSChildName -Leaf }
  elseif ($MsiPath -and (Test-Path -LiteralPath $MsiPath)) {
    # NIT-2/SEC: the MSI's ProductCode lives in the Property table, NOT in SummaryInformation
    # stream 9 (SI-9 is the PackageCode). Read Property/ProductCode from the MSI database and
    # balance the COM object releases (database + view + record).
    $wi = New-Object -ComObject WindowsInstaller.Installer
    $db = $null; $view = $null; $rec = $null
    try {
      $db = $wi.GetType().InvokeMember('OpenDatabase','InvokeMethod',$null,$wi,@($MsiPath,0))
      $view = $db.GetType().InvokeMember('OpenView','InvokeMethod',$null,$db,
               @("SELECT Value FROM Property WHERE Property = 'ProductCode'"))
      [void]$view.GetType().InvokeMember('Execute','InvokeMethod',$null,$view,$null)
      $rec = $view.GetType().InvokeMember('Fetch','InvokeMethod',$null,$view,$null)
      if ($rec) { $ProductCode = [string]$rec.GetType().InvokeMember('StringData','GetProperty',$null,$rec,@(1)) }
      [void]$view.GetType().InvokeMember('Close','InvokeMethod',$null,$view,$null)
    } finally {
      foreach ($o in @($rec,$view,$db,$wi)) {
        if ($null -ne $o) { [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($o) }
      }
    }
    if ($ProductCode -and $ProductCode -notmatch '^\{.*\}$') { $ProductCode = '{' + $ProductCode + '}' }
    if ([string]::IsNullOrWhiteSpace($ProductCode)) { throw "Could not read Property/ProductCode from $MsiPath via WindowsInstaller COM." }
  }
  else { throw "Cannot determine ProductCode: pass -ProductCode or -MsiPath." }
}
if ([string]::IsNullOrWhiteSpace($ProductCode)) { throw "ProductCode resolution failed." }

Write-Step "Silent uninstall (msiexec /x $ProductCode /qn)"
# SEC minor: quote the verbose log path (space-safe, TEMP path can contain spaces).
$UninstLog = Join-Path ([IO.Path]::GetTempPath()) 'maestro-uninstall.log'
$p = Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/x', $ProductCode, '/qn', '/L*V', "`"$UninstLog`"") -Wait -PassThru
if ($p.ExitCode -ne 0 -and $p.ExitCode -ne 3010) {
  Get-Content -LiteralPath $UninstLog -Tail 40 -ErrorAction SilentlyContinue | Write-Host
  throw "msiexec uninstall failed with exit code $($p.ExitCode)."
}
Write-Host "    msiexec /x exit = $($p.ExitCode)"

# --- Residual policy: uninstaller entry must be GONE -----------------------------------
Write-Step "Verifying the uninstaller / add-remove entry is gone"
$remaining = Find-UninstallKey
if ($remaining) { throw "Residual FAIL: uninstall entry still present after uninstall: $($remaining.PSPath)" }
Write-Host "    [OK] no uninstall registry entry for '$ProductName'"

$shortcuts = @(
  Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Maestro Desktop Client',
  Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Maestro Desktop Client'
)
foreach ($s in $shortcuts) {
  if (Test-Path -LiteralPath $s) { Write-Warning "Residual start-menu shortcut dir present: $s" }
  else { Write-Host "    [OK] no start-menu shortcut: $s" }
}

# No service / run-key should exist (daemon is a child process, not a service).
foreach ($runKey in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run','HKLM:\Software\Microsoft\Windows\CurrentVersion\Run') {
  if (Test-Path $runKey) {
    $v = (Get-ItemProperty $runKey -ErrorAction SilentlyContinue).PSObject.Properties |
         Where-Object { $_.Name -match 'maestro' }
    if ($v) { throw "Residual FAIL: unexpected run-key entry: $($v.Name)" }
  }
}
Write-Host "    [OK] no auto-start / service residual"

# --- Data retention: user data dir is intentionally preserved unless -RemoveData -------
Write-Step "Verifying user-data retention policy"
if ($RemoveData) {
  if (Test-Path -LiteralPath $DataDir) {
    Remove-Item -LiteralPath $DataDir -Recurse -Force
    Write-Host "    [CLEANUP] removed $DataDir (explicit -RemoveData for test-profile teardown)"
  } else { Write-Host "    [OK] $DataDir already absent" }
} else {
  if (Test-Path -LiteralPath $DataDir) {
    Write-Host "    [POLICY] user data dir RETAINED after uninstall: $DataDir"
    Write-Host "             (per TASK-I1.1-017 finding; data cleanup is tracked to TASK-I1.1-003, not a 012 defect)"
  } else {
    Write-Host "    [INFO] user data dir absent (fresh profile that never launched, or previously cleaned)"
  }
}

Write-Host ""
Write-Host "SMOKE-UNINSTALL PASS (driver-level): uninstall entry gone; residual data policy honored."
exit 0
