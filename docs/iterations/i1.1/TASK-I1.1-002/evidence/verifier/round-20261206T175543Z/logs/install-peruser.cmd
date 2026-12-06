@echo off
setlocal
set "MSI=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\src-tauri\desktop\target\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi"
set "LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261206T175543Z\logs\install-peruser.txt"
set "EXITFILE=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261206T175543Z\logs\install-peruser-exit.txt"
echo command=msiexec /i "%MSI%" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /L*+ "%LOG%" > "%EXITFILE%"
msiexec.exe /i "%MSI%" /qn ALLUSERS=2 MSIINSTALLPERUSER=1 /L*+ "%LOG%"
echo exit_code=%ERRORLEVEL% >> "%EXITFILE%"
endlocal
