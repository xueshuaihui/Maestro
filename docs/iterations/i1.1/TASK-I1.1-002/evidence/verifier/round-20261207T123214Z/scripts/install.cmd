@echo off
setlocal
set "MSI=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\src-tauri\desktop\target\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi"
set "EV=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261207T123214Z"
echo command=msiexec /i "%MSI%" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /L*+ "%EV%\logs\install-msi.log" > "%EV%\logs\install-exit.txt"
msiexec.exe /i "%MSI%" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /L*+ "%EV%\logs\install-msi.log"
echo exit_code=%ERRORLEVEL% >> "%EV%\logs\install-exit.txt"
endlocal
