$ErrorActionPreference = "Continue"
$out = "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\scripts\reg_probe.txt"
"PS_VERSION=" + $PSVersionTable.PSVersion.ToString() | Out-File -Encoding utf8 $out
"WHOAMI=" + (whoami) | Out-File -Append -Encoding utf8 $out
"ELEVATED=" + ([bool](([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))) | Out-File -Append -Encoding utf8 $out

$paths = @(
  "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
  "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
  "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*"
)
foreach ($p in $paths) {
  "=== $p ===" | Out-File -Append -Encoding utf8 $out
  $items = Get-ItemProperty $p -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like "*Maestro*" }
  if ($null -eq $items) {
    "  (no Maestro entry)" | Out-File -Append -Encoding utf8 $out
    continue
  }
  foreach ($i in $items) {
    "  PSChildName      = " + $i.PSChildName | Out-File -Append -Encoding utf8 $out
    "  DisplayName      = " + $i.DisplayName | Out-File -Append -Encoding utf8 $out
    "  DisplayVersion   = " + $i.DisplayVersion | Out-File -Append -Encoding utf8 $out
    "  Publisher        = " + $i.Publisher | Out-File -Append -Encoding utf8 $out
    "  InstallLocation  = " + $i.InstallLocation | Out-File -Append -Encoding utf8 $out
    "  UninstallString  = " + $i.UninstallString | Out-File -Append -Encoding utf8 $out
    "  ModifyPath       = " + $i.ModifyPath | Out-File -Append -Encoding utf8 $out
    "  EstimatedSize    = " + $i.EstimatedSize | Out-File -Append -Encoding utf8 $out
    "  InstallDate      = " + $i.InstallDate | Out-File -Append -Encoding utf8 $out
    "  InstallSource    = " + $i.InstallSource | Out-File -Append -Encoding utf8 $out
    "  NoModify/NoRepair= " + $i.NoModify + "/" + $i.NoRepair | Out-File -Append -Encoding utf8 $out
  }
}

"=== OS ===" | Out-File -Append -Encoding utf8 $out
$cv = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion"
"ProductName    = " + $cv.ProductName | Out-File -Append -Encoding utf8 $out
"DisplayVersion = " + $cv.DisplayVersion | Out-File -Append -Encoding utf8 $out
"CurrentBuild   = " + $cv.CurrentBuild + "." + $cv.UBR | Out-File -Append -Encoding utf8 $out
"EditionID      = " + $cv.EditionID | Out-File -Append -Encoding utf8 $out
"Architecture   = " + $env:PROCESSOR_ARCHITECTURE + " / " + $env:PROCESSOR_ARCHITEW6432 | Out-File -Append -Encoding utf8 $out
"OSARCH_OS      = " + (Get-CimInstance Win32_OperatingSystem).OSArchitecture | Out-File -Append -Encoding utf8 $out
"WebView2Client = " + ((Get-ItemProperty "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue).pv) | Out-File -Append -Encoding utf8 $out

"=== INSTALL DIR FILES ===" | Out-File -Append -Encoding utf8 $out
$dir = "C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client"
if (Test-Path $dir) {
  Get-ChildItem -Force $dir | ForEach-Object { "  " + $_.Name + " bytes=" + $_.Length + " mtime=" + $_.LastWriteTimeUtc.ToString("o") } | Out-File -Append -Encoding utf8 $out
} else { "  DIR MISSING" | Out-File -Append -Encoding utf8 $out }

"=== PROFILE DIR ===" | Out-File -Append -Encoding utf8 $out
$pd = "C:\Users\xuesh\AppData\Local\local.maestro.desktop"
if (Test-Path $pd) {
  "  root mtime=" + (Get-Item $pd).LastWriteTimeUtc.ToString("o") | Out-File -Append -Encoding utf8 $out
  Get-ChildItem -Force $pd | ForEach-Object { "  " + $_.Name + " mtime=" + $_.LastWriteTimeUtc.ToString("o") + " type=" + $(if ($_.PSIsContainer) {"dir"} else {"file"}) } | Out-File -Append -Encoding utf8 $out
} else { "  PROFILE DIR MISSING" | Out-File -Append -Encoding utf8 $out }

"=== SHORTCUTS ===" | Out-File -Append -Encoding utf8 $out
$sm = "C:\Users\xuesh\AppData\Roaming\Microsoft\Windows\Start Menu\Programs"
Get-ChildItem -Recurse -Filter "*Maestro*" $sm -ErrorAction SilentlyContinue | ForEach-Object { "  " + $_.FullName } | Out-File -Append -Encoding utf8 $out
$desk = "C:\Users\xuesh\Desktop"
Get-ChildItem -Filter "*Maestro*" $desk -ErrorAction SilentlyContinue | ForEach-Object { "  " + $_.FullName } | Out-File -Append -Encoding utf8 $out

"DONE" | Out-File -Append -Encoding utf8 $out
