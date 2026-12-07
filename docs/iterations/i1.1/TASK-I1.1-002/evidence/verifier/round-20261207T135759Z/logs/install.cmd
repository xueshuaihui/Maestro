@echo off
setlocal
set "MSI=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\src-tauri\desktop\target\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi"
set "LOG=%~dp0install.log"
echo === install start %DATE% %TIME% === > "%~dp0install-exit.txt"
start /wait "" msiexec.exe /i "%MSI%" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /L*+ "%LOG%"
echo exit_code=%ERRORLEVEL% >> "%~dp0install-exit.txt"
endlocal
