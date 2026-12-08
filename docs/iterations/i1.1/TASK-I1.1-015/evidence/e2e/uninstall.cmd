@echo off
rem G-E2E uninstall leg: silent removal of the per-user MSI that was installed
rem from the PR head build. Log is verbose so residuals can be audited.
set LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-015\evidence\e2e\uninstall.log
msiexec /x {038E7EFE-2FA7-4B81-BD93-7C04CAC94CF9} /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /l*v "%LOG%"
echo exit=%ERRORLEVEL% > "%~dp0uninstall.exit"
