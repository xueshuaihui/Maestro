#requires -Version 5.1
<#
  Install / verify the TASK-I0.1-009 NSIS per-user harness.
  No elevation, no HKLM writes, no SmartScreen / Defender bypass.
  Usage: powershell -NoProfile -ExecutionPolicy Bypass -File install.ps1 [-DryRun]

  Install root (authoritative, R-1):
    %LOCALAPPDATA%\Maestro Spike Harness I0.1-009
  Tauri's NSIS template writes `StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"`
  for `bundle.windows.nsis.installMode=currentUser`, so there is NO `Programs\`
  layer. The legacy `%LOCALAPPDATA%\Programs\<ProductName>` path is kept only as
  a candidate and only when the HKCU `InstallLocation` agrees with it; every
  candidate is built from a fixed base + the product name (nothing from argv).

  Auditable exit codes: 1=INSTALLER_NOT_FOUND, 2=BUNDLE_ID_MISMATCH,
                        3=SMOKE_START_FAILED, 4=INSTALL_FAILED
  The exits go through Fail() because `Write-Error` under
  `$ErrorActionPreference="Stop"` aborts the script with exit 1 (R-6).
#>
param([switch]$DryRun)

$ErrorActionPreference = "Stop"
$ProductName = "Maestro Spike Harness I0.1-009"
$BundleId = "com.maestro.spike.i0.1-009"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$NsisDir = Join-Path $Here "src-tauri/target/release/bundle/nsis"
$ExpectedVersion = "0.1.0"

function Fail([int]$code, [string]$message) {
  [Console]::Error.WriteLine($message)
  exit $code
}

function ConvertFrom-RegistryPath {
  param([string]$Value)
  if ($null -eq $Value) { return "" }
  $text = ([string]$Value).Trim()
  while ($text.Length -ge 2 -and $text.StartsWith('"') -and $text.EndsWith('"')) {
    $text = $text.Substring(1, $text.Length - 2).Trim()
  }
  return $text
}

function Get-FullPathOrNull {
  param([string]$Candidate)
  if ([string]::IsNullOrWhiteSpace($Candidate)) { return $null }
  try { return [IO.Path]::GetFullPath($Candidate) } catch { return $null }
}

# Whitelist only: <base>\<ProductName> for base=%LOCALAPPDATA% (authoritative
# NSIS layout) and base=%LOCALAPPDATA%\Programs (legacy layout, candidate only).
function Get-InstallRootCandidates {
  $localAppData = Get-FullPathOrNull $env:LOCALAPPDATA
  if ($null -eq $localAppData) { return @() }
  $bases = @($localAppData, (Join-Path $localAppData "Programs"))
  $roots = @()
  foreach ($base in $bases) {
    $full = Get-FullPathOrNull (Join-Path $base $ProductName)
    if ($null -eq $full) { continue }
    if ((Split-Path -Leaf $full) -ne $ProductName) { continue }
    $parent = Get-FullPathOrNull (Split-Path -Parent $full)
    if ($null -eq $parent) { continue }
    $parentAllowed = $false
    foreach ($allowed in $bases) {
      $allowedFull = Get-FullPathOrNull $allowed
      if ($null -ne $allowedFull -and $parent.Equals($allowedFull.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase)) {
        $parentAllowed = $true
      }
    }
    if (-not $parentAllowed) { continue }
    if ($roots -notcontains $full) { $roots += $full }
  }
  return $roots
}

function Test-ExpectedRoot {
  param([string]$Candidate, [string[]]$Roots)
  $actual = Get-FullPathOrNull (ConvertFrom-RegistryPath $Candidate)
  if ($null -eq $actual) { return $false }
  foreach ($root in $Roots) {
    if ($actual.TrimEnd('\').Equals($root.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase)) {
      return $true
    }
  }
  return $false
}

$installRoots = @(Get-InstallRootCandidates)
if ($installRoots.Count -eq 0) {
  Fail 4 "INSTALL_FAILED: LOCALAPPDATA is unresolved ('$env:LOCALAPPDATA'); refusing to guess an install root"
}
# Authoritative root: %LOCALAPPDATA%\<ProductName>, never Programs\ first.
$installRoot = $installRoots[0]

$installer = Get-ChildItem -LiteralPath $NsisDir -Filter "*-setup.exe" -File -ErrorAction SilentlyContinue |
  Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($null -eq $installer) {
  Fail 1 "INSTALLER_NOT_FOUND: $NsisDir (run 'pnpm --dir spikes/i0.1/TASK-I0.1-009 build:win' first)"
}
if ($installer.Name -notlike "*${ExpectedVersion}*x64-setup.exe") {
  Fail 2 "BUNDLE_ID_MISMATCH: unexpected installer name $($installer.Name)"
}
$hash = (Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Output "installer: $($installer.FullName)"
Write-Output "bundle_id: $BundleId"
Write-Output "sha256(installer)=$hash"
Write-Output "installer_version=$ExpectedVersion"
Write-Output "install_root: $installRoot"

if ($DryRun) {
  Write-Output "dry_run: installer validated; no installation performed; install_root=$installRoot"
  exit 0
}

# NSIS /S is the documented silent switch. It writes HKCU + %LOCALAPPDATA%
# only because bundle.windows.nsis.installMode=currentUser.
$p = Start-Process -FilePath $installer.FullName -ArgumentList "/S" -Wait -PassThru
if ($p.ExitCode -ne 0) {
  Fail 4 "INSTALL_FAILED: NSIS exit=$($p.ExitCode)"
}

# Cross-check the root NSIS actually used: read HKCU InstallLocation (quoted by
# NSIS) and require it to be one of the whitelisted roots. A missing key is
# reported but not fatal (a silent /S run always writes it).
$key = Get-ChildItem "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue |
  Where-Object { (Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq $ProductName } |
  Select-Object -First 1
if ($null -ne $key) {
  $rawLocation = [string](Get-ItemProperty -LiteralPath $key.PSPath).InstallLocation
  $normalizedLocation = ConvertFrom-RegistryPath $rawLocation
  Write-Output "install_location: raw='$rawLocation' normalized='$normalizedLocation'"
  if (-not [string]::IsNullOrWhiteSpace($normalizedLocation)) {
    if (-not (Test-ExpectedRoot -Candidate $rawLocation -Roots $installRoots)) {
      Fail 4 "INSTALL_FAILED: InstallLocation '$normalizedLocation' is outside the whitelisted roots ($($installRoots -join ', '))"
    }
    $installRoot = Get-FullPathOrNull $normalizedLocation
  }
} else {
  Write-Output "install_location: <absent>; using authoritative root $installRoot"
}

$candidates = @(
  (Join-Path $installRoot "maestro-spike-harness.exe"),
  (Join-Path $installRoot "bin\maestro-spike-harness.exe")
)
$exe = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if ($null -eq $exe) {
  Fail 3 "SMOKE_START_FAILED: installed executable not found under $installRoot"
}
$fingerprint = & $exe --print-build-info 2>$null
if ($LASTEXITCODE -ne 0 -or $fingerprint -notmatch '"git_sha"') {
  Fail 3 "SMOKE_START_FAILED: $exe --print-build-info returned $LASTEXITCODE"
}
Write-Output "installed: $exe"
Write-Output "build_fingerprint: $fingerprint"
Write-Output "next: start '$ProductName' from the Start menu; SmartScreen (unsigned) requires 更多信息 → 仍要运行"
exit 0
