@echo off
rem Per-user install of the TASK-I1.1-017 MSI built from head 318ef595.
set "MSI=D:\maestro-build\client017\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi"
set "LOG=C:\Users\xuesh\.maestro\worktrees\w-client-017\docs\iterations\i1.1\TASK-I1.1-017\evidence\verifier\round-20261212T043038Z\logs\msi-install-verbose.log"
echo INSTALL_START %DATE% %TIME% > "%LOG%"
msiexec.exe /i "%MSI%" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /L*V "%LOG%"
echo INSTALL_EXIT=%ERRORLEVEL% >> "%LOG%"
