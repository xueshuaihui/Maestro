#requires -Version 5.1
<#
  Install / verify the TASK-I0.1-009 NSIS per-user harness.
  No elevation, no HKLM writes, no SmartScreen / Defender bypass.
  Usage: powershell -NoProfile -ExecutionPolicy Bypass -File install.ps1 [-DryRun]
  Auditable exit codes: 1=INSTALLER_NOT_FOUND, 2=BUNDLE_ID_MISMATCH,
                        3=SMOKE_START_FAILED, 4=INSTALL_FAILED
#>
param([switch]$DryRun)

$ErrorActionPreference = "Stop"
$ProductName = "Maestro Spike Harness I0.1-009"
$BundleId = "com.maestro.spike.i0.1-009"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$NsisDir = Join-Path $Here "src-tauri/target/release/bundle/nsis"
$ExpectedVersion = "0.1.0"

$installer = Get-ChildItem -LiteralPath $NsisDir -Filter "*-setup.exe" -File -ErrorAction SilentlyContinue |
  Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($null -eq $installer) {
  Write-Error "INSTALLER_NOT_FOUND: $NsisDir (run 'pnpm --dir spikes/i0.1/TASK-I0.1-009 build:win' first)"
  exit 1
}
if ($installer.Name -notlike "*${ExpectedVersion}*x64-setup.exe") {
  Write-Error "BUNDLE_ID_MISMATCH: unexpected installer name $($installer.Name)"
  exit 2
}
$hash = (Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Output "installer: $($installer.FullName)"
Write-Output "bundle_id: $BundleId"
Write-Output "sha256(installer)=$hash"
Write-Output "installer_version=$ExpectedVersion"

if ($DryRun) {
  Write-Output "dry_run: installer validated; no installation performed"
  exit 0
}

# NSIS /S is the documented silent switch. It writes HKCU + %LOCALAPPDATA%
# only because bundle.windows.nsis.installMode=currentUser.
$p = Start-Process -FilePath $installer.FullName -ArgumentList "/S" -Wait -PassThru
if ($p.ExitCode -ne 0) {
  Write-Error "INSTALL_FAILED: NSIS exit=$($p.ExitCode)"
  exit 4
}

$installRoot = Join-Path $env:LOCALAPPDATA "Programs\$ProductName"
$candidates = @(
  (Join-Path $installRoot "maestro-spike-harness.exe"),
  (Join-Path $installRoot "bin\maestro-spike-harness.exe")
)
$exe = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if ($null -eq $exe) {
  Write-Error "SMOKE_START_FAILED: installed executable not found under $installRoot"
  exit 3
}
$fingerprint = & $exe --print-build-info 2>$null
if ($LASTEXITCODE -ne 0 -or $fingerprint -notmatch '"git_sha"') {
  Write-Error "SMOKE_START_FAILED: $exe --print-build-info returned $LASTEXITCODE"
  exit 3
}
Write-Output "installed: $exe"
Write-Output "build_fingerprint: $fingerprint"
Write-Output "next: start '$ProductName' from the Start menu; SmartScreen (unsigned) requires 更多信息 → 仍要运行"
exit 0
