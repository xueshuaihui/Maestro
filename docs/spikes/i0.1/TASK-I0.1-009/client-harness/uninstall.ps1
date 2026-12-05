#requires -Version 5.1
<#
  Remove ONLY the TASK-I0.1-009 per-user harness. Refuses to touch any
  installation whose displayed product name is not this spike, whose
  InstallLocation points elsewhere, or whose UninstallString resolves to an
  executable outside the expected install directory.

  Usage:
    powershell -NoProfile -ExecutionPolicy Bypass -File uninstall.ps1 [-DryRun]
    powershell -NoProfile -ExecutionPolicy Bypass -File uninstall.ps1 -SelfTest

  Exit codes: 0=ok, 2=SELF_TEST_FAILED, 3=BUNDLE_ID_MISMATCH
#>
param([switch]$DryRun, [switch]$SelfTest)

$ErrorActionPreference = "Stop"
$ProductName = "Maestro Spike Harness I0.1-009"
$BundleId = "com.maestro.spike.i0.1-009"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$ProductName"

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

function Test-ExpectedRoot {
  param([string]$Candidate)
  $expected = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
  $actual = [IO.Path]::GetFullPath($Candidate).TrimEnd('\')
  return $actual.Equals($expected, [StringComparison]::OrdinalIgnoreCase)
}

function Test-WithinExpectedRoot {
  param([string]$Candidate)
  $expected = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\') + '\'
  try { $actual = [IO.Path]::GetFullPath($Candidate) } catch { return $false }
  return $actual.StartsWith($expected, [StringComparison]::OrdinalIgnoreCase)
}

if ($SelfTest) {
  $fakeExe = Join-Path $InstallDir 'Uninstall Maestro Spike Harness I0.1-009.exe'
  $quotedInput = '"' + $fakeExe + '" /S'
  $parsed = Get-UninstallCommand -UninstallStringValue $quotedInput
  if (-not $parsed -or $parsed.Exe -ne $fakeExe) {
    Write-Error 'SELF_TEST_FAILED: quoted executable with spaces was not parsed intact'
    exit 2
  }
  if (-not (Test-WithinExpectedRoot -Candidate $parsed.Exe)) {
    Write-Error 'SELF_TEST_FAILED: expected install directory was not accepted'
    exit 2
  }
  if (-not (Test-ExpectedRoot -Candidate $InstallDir)) {
    Write-Error 'SELF_TEST_FAILED: install directory identity check failed'
    exit 2
  }
  $outside = Get-UninstallCommand -UninstallStringValue '"C:\Program Files\Other App\uninstall.exe"'
  if ($outside -and (Test-WithinExpectedRoot -Candidate $outside.Exe)) {
    Write-Error 'SELF_TEST_FAILED: an outside executable was accepted'
    exit 2
  }
  Write-Output "self_test: PASS (quoted exe with spaces parsed; outside path refused; expected root=$InstallDir)"
  exit 0
}

$keys = @(Get-ChildItem "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue |
  Where-Object { (Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq $ProductName })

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

  # Registry InstallLocation is authoritative for the safety guard; if it is
  # absent the hardcoded expected path is used, never a string from argv.
  $installLocation = [string]$props.InstallLocation
  if (-not [string]::IsNullOrWhiteSpace($installLocation) -and -not (Test-ExpectedRoot -Candidate $installLocation)) {
    Write-Error "BUNDLE_ID_MISMATCH: InstallLocation=$installLocation is outside $InstallDir; refusing"
    exit 3
  }

  $parsed = Get-UninstallCommand -UninstallStringValue ([string]$props.UninstallString)
  if ($parsed) {
    if (-not (Test-WithinExpectedRoot -Candidate $parsed.Exe)) {
      Write-Error "BUNDLE_ID_MISMATCH: UninstallString exe=$($parsed.Exe) is outside $InstallDir; refusing"
      exit 3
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

  if ($DryRun) {
    Write-Output "dry_run: would remove registry key $($key.PSChildName)"
  } else {
    Remove-Item -LiteralPath $key.PSPath -Force
  }
}

if (Test-Path -LiteralPath $InstallDir) {
  $item = Get-Item -LiteralPath $InstallDir -Force
  if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
    Write-Error "BUNDLE_ID_MISMATCH: $InstallDir is a reparse point; refusing to delete"
    exit 3
  }
  if (-not (Test-ExpectedRoot -Candidate $item.FullName)) {
    Write-Error "BUNDLE_ID_MISMATCH: resolved $($item.FullName) is not $InstallDir; refusing"
    exit 3
  }
  if ($DryRun) {
    Write-Output "dry_run: would remove $InstallDir"
  } else {
    Remove-Item -LiteralPath $InstallDir -Recurse -Force
    Write-Output "removed: $InstallDir"
  }
}
Write-Output "bundle_id: $BundleId"
exit 0
