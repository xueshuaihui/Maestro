#requires -Version 5.1
<#
  Remove ONLY the TASK-I0.1-009 per-user harness. Refuses to touch any
  installation whose displayed product name is not this spike, whose
  InstallLocation points outside the whitelisted install roots, or whose
  UninstallString resolves to an executable outside the expected root.

  Install root (authoritative, R-1):
    %LOCALAPPDATA%\Maestro Spike Harness I0.1-009
  Tauri's NSIS template writes `StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"`
  when `bundle.windows.nsis.installMode=currentUser`, so there is NO `Programs\`
  layer. The legacy `%LOCALAPPDATA%\Programs\<ProductName>` path stays in the
  candidate list for older builds, but it is only accepted when the registry
  `InstallLocation` agrees with it. Every candidate is built by joining a fixed
  whitelist base with the product name; no path from argv/registry is ever used
  as a deletion target on its own.

  Registry strings are quoted by NSIS (`"$INSTDIR"`), so every value is
  normalised (strip surrounding double quotes and whitespace) and every
  GetFullPath call is guarded: an unparsable value counts as "no match" with an
  auditable message instead of crashing the script (R-2).

  Usage:
    powershell -NoProfile -ExecutionPolicy Bypass -File uninstall.ps1 [-DryRun]
    powershell -NoProfile -ExecutionPolicy Bypass -File uninstall.ps1 -SelfTest

  Exit codes: 0=ok, 2=SELF_TEST_FAILED, 3=BUNDLE_ID_MISMATCH
#>
param([switch]$DryRun, [switch]$SelfTest)

$ErrorActionPreference = "Stop"
$ProductName = "Maestro Spike Harness I0.1-009"
$BundleId = "com.maestro.spike.i0.1-009"

# Single exit path so the documented codes are really reachable (R-6):
# `Write-Error` under $ErrorActionPreference="Stop" aborts with exit 1.
function Fail([int]$code, [string]$message) {
  [Console]::Error.WriteLine($message)
  exit $code
}

# --- registry / path normalisation (R-2) -------------------------------------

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

# Whitelist only: <base>\<ProductName> for base=%LOCALAPPDATA% (authoritative)
# and base=%LOCALAPPDATA%\Programs (legacy layout). Nothing else can be built.
function Get-LocalAppDataBase {
  return Get-FullPathOrNull $env:LOCALAPPDATA
}

function Get-InstallRootCandidates {
  $localAppData = Get-LocalAppDataBase
  if ($null -eq $localAppData) { return @() }
  $bases = @($localAppData, (Join-Path $localAppData "Programs"))
  $roots = @()
  foreach ($base in $bases) {
    $full = Get-FullPathOrNull (Join-Path $base $ProductName)
    if ($null -eq $full) { continue }
    # Guard against a malformed LOCALAPPDATA: the leaf must be exactly the
    # product name and the parent must be one of the whitelisted bases.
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

# Returns the whitelisted root a registry string resolves to, or $null.
# Never throws: an unparsable value is a non-match, reported by the caller.
function Get-MatchingInstallRoot {
  param([string]$Candidate)
  $normalized = ConvertFrom-RegistryPath $Candidate
  $actual = Get-FullPathOrNull $normalized
  if ($null -eq $actual) { return $null }
  foreach ($root in $script:InstallRootCandidates) {
    if ($actual.TrimEnd('\').Equals($root.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase)) {
      return $root
    }
  }
  return $null
}

function Test-ExpectedRoot {
  param([string]$Candidate)
  return ($null -ne (Get-MatchingInstallRoot -Candidate $Candidate))
}

function Test-WithinRoot {
  param([string]$Candidate, [string]$Root)
  $expected = Get-FullPathOrNull $Root
  $actual = Get-FullPathOrNull (ConvertFrom-RegistryPath $Candidate)
  if ($null -eq $expected -or $null -eq $actual) { return $false }
  $prefix = $expected.TrimEnd('\') + '\'
  return $actual.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
}

function Get-UninstallCommand {
  param([string]$UninstallStringValue)
  if ([string]::IsNullOrWhiteSpace($UninstallStringValue)) { return $null }
  # NSIS quotes the executable because the install path contains spaces.
  # Match the quoted executable first, then fall back to a leading bare .exe.
  $quoted = [regex]::Match($UninstallStringValue, '"([^"]+\.exe)"', [Text.RegularExpressions.RegexOptions]::IgnoreCase)
  if ($quoted.Success) {
    return [pscustomobject]@{
      Exe  = $quoted.Groups[1].Value
      Args = $UninstallStringValue.Substring($quoted.Index + $quoted.Length).Trim()
    }
  }
  $bare = [regex]::Match($UninstallStringValue, '^\s*([^\s]+\.exe)', [Text.RegularExpressions.RegexOptions]::IgnoreCase)
  if ($bare.Success) {
    return [pscustomobject]@{
      Exe  = $bare.Groups[1].Value
      Args = $UninstallStringValue.Substring($bare.Index + $bare.Length).Trim()
    }
  }
  return $null
}

$script:InstallRootCandidates = @(Get-InstallRootCandidates)
if ($script:InstallRootCandidates.Count -eq 0) {
  Fail 3 "BUNDLE_ID_MISMATCH: LOCALAPPDATA is unresolved ('$env:LOCALAPPDATA'); refusing to guess an install root"
}
# Authoritative root: %LOCALAPPDATA%\<ProductName> (never Programs\ first).
$InstallDir = $script:InstallRootCandidates[0]

if ($SelfTest) {
  $checks = 0
  $fakeExe = Join-Path $InstallDir 'Uninstall Maestro Spike Harness I0.1-009.exe'

  # 1) quoted UninstallString with spaces parses back intact
  $parsed = Get-UninstallCommand -UninstallStringValue ('"' + $fakeExe + '" /S')
  if (-not $parsed -or $parsed.Exe -ne $fakeExe) {
    Fail 2 'SELF_TEST_FAILED: quoted executable with spaces was not parsed intact'
  }
  if (-not (Test-WithinRoot -Candidate $parsed.Exe -Root $InstallDir)) {
    Fail 2 "SELF_TEST_FAILED: executable under the authoritative root was refused ($($parsed.Exe))"
  }
  $checks++

  # 2) InstallLocation arrives quoted by NSIS and must still match, without
  #    throwing "illegal characters in path" (the R-2 crash).
  $quotedLocation = '"' + $InstallDir + '"'
  try {
    $matchedRoot = Get-MatchingInstallRoot -Candidate $quotedLocation
  } catch {
    Fail 2 "SELF_TEST_FAILED: quoted InstallLocation threw: $($_.Exception.Message)"
  }
  if ($null -eq $matchedRoot -or $matchedRoot -ne $InstallDir) {
    Fail 2 "SELF_TEST_FAILED: quoted InstallLocation $quotedLocation did not resolve to $InstallDir"
  }
  # An unparsable value must be a quiet non-match, not a crash.
  if (Test-ExpectedRoot -Candidate 'not a path' -or (Get-MatchingInstallRoot -Candidate 'not a path') -ne $null) {
    Fail 2 'SELF_TEST_FAILED: an unparsable InstallLocation was accepted'
  }
  $checks++

  # 3) The real layout has NO Programs\ layer: the root's parent is exactly
  #    %LOCALAPPDATA% and its leaf is exactly the product name.
  $localAppData = Get-LocalAppDataBase
  $parentOfRoot = Get-FullPathOrNull (Split-Path -Parent $InstallDir)
  if ($null -eq $localAppData -or $null -eq $parentOfRoot -or
      -not $parentOfRoot.Equals($localAppData.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase)) {
    Fail 2 "SELF_TEST_FAILED: authoritative root $InstallDir is not directly under %LOCALAPPDATA% ($localAppData)"
  }
  if ((Split-Path -Leaf $InstallDir) -ne $ProductName) {
    Fail 2 "SELF_TEST_FAILED: authoritative root leaf is not '$ProductName' ($InstallDir)"
  }
  $legacyRoot = Join-Path $localAppData "Programs\$ProductName"
  if ($InstallDir -eq (Get-FullPathOrNull $legacyRoot)) {
    Fail 2 'SELF_TEST_FAILED: the legacy Programs\ path was chosen as the authoritative root'
  }
  $checks++

  # 4) Anything outside the whitelist must be refused.
  $outsideExe = 'C:\Program Files\Other App\uninstall.exe'
  $outsideParsed = Get-UninstallCommand -UninstallStringValue ('"' + $outsideExe + '"')
  if ($null -eq $outsideParsed) { Fail 2 'SELF_TEST_FAILED: outside UninstallString did not parse' }
  if (Test-WithinRoot -Candidate $outsideParsed.Exe -Root $InstallDir) {
    Fail 2 'SELF_TEST_FAILED: an outside executable was accepted'
  }
  if (Test-ExpectedRoot -Candidate '"C:\Program Files\Other App"') {
    Fail 2 'SELF_TEST_FAILED: an outside InstallLocation was accepted'
  }
  $sibling = Get-FullPathOrNull (Join-Path $localAppData 'Maestro Spike Harness I0.1-009-evil')
  if ($null -ne $sibling -and (Test-ExpectedRoot -Candidate $sibling)) {
    Fail 2 'SELF_TEST_FAILED: a sibling directory with a different leaf was accepted'
  }
  if (Test-WithinRoot -Candidate '"C:\Windows\System32\cmd.exe"' -Root $InstallDir) {
    Fail 2 'SELF_TEST_FAILED: an unrelated system executable was accepted'
  }
  $checks++

  Write-Output "self_test: PASS ($checks assertions: quoted UninstallString parsed; quoted InstallLocation normalised; authoritative root=$InstallDir has no Programs\ layer; outside/sibling paths refused)"
  exit 0
}

$keys = @(Get-ChildItem "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue |
  Where-Object { (Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq $ProductName })

if ($keys.Count -eq 0) {
  Write-Output "not installed (no HKCU Uninstall entry for $ProductName)"
  foreach ($root in $script:InstallRootCandidates) {
    if (Test-Path -LiteralPath $root) {
      Fail 3 "BUNDLE_ID_MISMATCH: $root exists without the expected Uninstall entry; refusing to delete"
    }
  }
  exit 0
}

$activeRoot = $InstallDir
$removedKey = $false
foreach ($key in $keys) {
  $props = Get-ItemProperty -LiteralPath $key.PSPath
  Write-Output "uninstall_entry: $($key.PSChildName) display=$($props.DisplayName) version=$($props.DisplayVersion)"

  # Registry InstallLocation is authoritative for the safety guard; a quoted
  # value is normalised first (NSIS writes "$\"$INSTDIR$\""). If it is absent
  # the whitelisted expected root is used, never a string from argv.
  $rawLocation = [string]$props.InstallLocation
  $normalizedLocation = ConvertFrom-RegistryPath $rawLocation
  if (-not [string]::IsNullOrWhiteSpace($normalizedLocation)) {
    $matched = Get-MatchingInstallRoot -Candidate $rawLocation
    if ($null -eq $matched) {
      Fail 3 "BUNDLE_ID_MISMATCH: InstallLocation raw='$rawLocation' normalized='$normalizedLocation' is outside the whitelisted roots ($($script:InstallRootCandidates -join ', ')); refusing"
    }
    $activeRoot = $matched
    Write-Output "install_location: raw='$rawLocation' normalized='$normalizedLocation' root=$activeRoot"
  } else {
    Write-Output "install_location: <absent>; using authoritative root $activeRoot"
  }

  $parsed = Get-UninstallCommand -UninstallStringValue ([string]$props.UninstallString)
  if ($parsed) {
    if (-not (Test-WithinRoot -Candidate $parsed.Exe -Root $activeRoot)) {
      Fail 3 "BUNDLE_ID_MISMATCH: UninstallString exe=$($parsed.Exe) is outside $activeRoot; refusing"
    }
    $argsText = ($parsed.Args + ' /S').Trim()
    if ($DryRun) {
      Write-Output "dry_run: would start $($parsed.Exe) args=$argsText"
    } else {
      Start-Process -FilePath $parsed.Exe -ArgumentList $argsText -Wait | Out-Null
    }
  } else {
    Write-Output "uninstall_entry: no UninstallString; removing registry key and directory only"
  }

  # The NSIS uninstaller already ran `DeleteRegKey SHCTX "${UNINSTKEY}"`, so the
  # key is usually gone at this point. Re-checking keeps the exit code at 0
  # instead of a regression to ItemNotFoundException (R-3).
  if ($DryRun) {
    Write-Output "dry_run: would remove registry key $($key.PSChildName) if still present"
  } elseif (Test-Path -LiteralPath $key.PSPath) {
    Remove-Item -LiteralPath $key.PSPath -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $key.PSPath) {
      Write-Output "warning: registry key $($key.PSChildName) still present after removal attempt"
    } else {
      $removedKey = $true
    }
  } else {
    Write-Output "registry_key: $($key.PSChildName) already removed by the NSIS uninstaller"
  }
}
if ($removedKey) { Write-Output "registry_key_removed: true" }

if (Test-Path -LiteralPath $activeRoot) {
  $item = Get-Item -LiteralPath $activeRoot -Force
  if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
    Fail 3 "BUNDLE_ID_MISMATCH: $activeRoot is a reparse point; refusing to delete"
  }
  if (-not (Test-ExpectedRoot -Candidate $item.FullName)) {
    Fail 3 "BUNDLE_ID_MISMATCH: resolved $($item.FullName) is not a whitelisted install root; refusing"
  }
  if ($DryRun) {
    Write-Output "dry_run: would remove $($item.FullName)"
  } else {
    Remove-Item -LiteralPath $item.FullName -Recurse -Force
    Write-Output "removed: $($item.FullName)"
  }
}
Write-Output "bundle_id: $BundleId"
exit 0
