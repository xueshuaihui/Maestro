$ErrorActionPreference = 'Stop'
$round = 'C:\Users\xuesh\.maestro\worktrees\w-client-016c\docs\iterations\i1.1\TASK-I1.1-016\evidence\verifier\round-20261209T134557Z'
$msi = 'D:\maestro-build\client3\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi'
$log = Join-Path $round 'logs\msi-install.log'
$verbose = Join-Path $round 'logs\msi-install-verbose.log'
Write-Output ("INSTALL_START " + (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'))
Write-Output ("MSI=" + $msi)
$p = Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', "`"$msi`"", '/qn', 'ALLUSERS=2', 'MSIINSTALLPERUSER=1', '/L*V', "`"$verbose`"") -Wait -PassThru
Write-Output ("INSTALL_EXIT=" + $p.ExitCode)
$exe = 'C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe'
if (Test-Path $exe) {
  $h = (Get-FileHash -Algorithm SHA256 -Path $exe).Hash
  $f = Get-Item $exe
  Write-Output ("INSTALLED_EXE=" + $exe)
  Write-Output ("INSTALLED_EXE_BYTES=" + $f.Length)
  Write-Output ("INSTALLED_EXE_SHA256=" + $h)
  Write-Output ("INSTALLED_EXE_MTIME_UTC=" + $f.LastWriteTimeUtc.ToString('yyyy-MM-ddTHH:mm:ssZ'))
}
