@echo off
rem Reproduction attempt: plain per-machine install request (no ALLUSERS=2 /
rem MSIINSTALLPERUSER=1) from this non-elevated session. Expected to fail with 1603.
set "MSI=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\src-tauri\desktop\target\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi"
set "LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\install-permachine-fail.log"
set "OUT=%~dp0permmachine-install.out.txt"
echo PERMACHINE_ATTEMPT=%DATE% %TIME% > "%OUT%"
msiexec /i "%MSI%" /qn /norestart /l*v "%LOG%"
echo MSIEXEC_EXIT=%ERRORLEVEL% >> "%OUT%"
