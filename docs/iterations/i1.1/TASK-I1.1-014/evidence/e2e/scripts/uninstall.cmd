@echo off
rem Uninstall step (final action of this review): msiexec /x by ProductCode, quiet.
set "LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\uninstall.log"
set "OUT=%~dp0uninstall.out.txt"
echo UNINSTALL_AT=%DATE% %TIME% > "%OUT%"
echo PRODUCTCODE={3728DADD-9F90-469F-BAFB-25CEBF9656C0} >> "%OUT%"
msiexec /x "{3728DADD-9F90-469F-BAFB-25CEBF9656C0}" /qn /norestart /l*v "%LOG%"
echo MSIEXEC_UNINSTALL_EXIT=%ERRORLEVEL% >> "%OUT%"
