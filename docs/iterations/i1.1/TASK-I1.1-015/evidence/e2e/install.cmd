@echo off
rem G-E2E install leg, re-run for a clean, timestamped record of the PR-head MSI
rem (same artifact that was uninstalled at 14:25Z; sha256 pinned in installer-sha256.txt).
set MSI=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\src-tauri\desktop\target\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi
set LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-015\evidence\e2e\install-e2e.log
msiexec /i "%MSI%" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /l*v "%LOG%"
echo exit=%ERRORLEVEL% > "%~dp0install-e2e.exit"
