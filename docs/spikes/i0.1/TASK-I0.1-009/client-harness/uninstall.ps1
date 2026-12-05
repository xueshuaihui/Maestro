#requires -Version 5.1
<#
  Remove ONLY the TASK-I0.1-009 per-user harness. Refuses to touch any
  installation whose displayed product name is not this spike.
  Usage: powershell -NoProfile -ExecutionPolicy Bypass -File uninstall.ps1 [-DryRun]
  Exit codes: 0=ok, 3=BUNDLE_ID_MISMATCH
#>
param([switch]$DryRun)

$ErrorActionPreference = "Stop"
$ProductName = "Maestro Spike Harness I0.1-009"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$ProductName"

$keys = Get-ChildItem "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue |
  Where-Object { (Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq $ProductName }

if ($keys.Count -eq 0) {
  Write-Output "not installed (no HKCU Uninstall entry for $ProductName)"
  if (Test-Path -LiteralPath $InstallDir) {
    Write-Error "BUNDLE_ID_MISMATCH: $InstallDir exists without the expected Uninstall entry; refusing to delete"
    exit 3
  }
  exit 0
}

foreach ($key in $keys) {
  $props = Get-ItemProperty -LiteralPath $key.PSPath
  Write-Output "uninstall_entry: $($key.PSChildName) display=$($props.DisplayName) version=$($props.DisplayVersion)"
  if (-not $DryRun) {
    if ($props.UninstallString) {
      $cmd = $props.UninstallString -replace '"', ''
      if ($cmd -match '\.exe') {
        $parts = $cmd -split ' ', 2
        Start-Process -FilePath $parts[0] -ArgumentList ($parts[1] + ' /S') -Wait | Out-Null
      }
    }
    Remove-Item -LiteralPath $key.PSPath -Force -ErrorAction SilentlyContinue
  }
}

if (Test-Path -LiteralPath $InstallDir) {
  if ($DryRun) {
    Write-Output "dry_run: would remove $InstallDir"
  } else {
    Remove-Item -LiteralPath $InstallDir -Recurse -Force
    Write-Output "removed: $InstallDir"
  }
}
Write-Output "bundle_id: com.maestro.spike.i0.1-009"
exit 0
