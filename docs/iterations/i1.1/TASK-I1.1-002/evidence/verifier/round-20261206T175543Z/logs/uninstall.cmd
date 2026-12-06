@echo off
setlocal
set "LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261206T175543Z\logs\uninstall.txt"
set "EXITFILE=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261206T175543Z\logs\uninstall-exit.txt"
echo command=msiexec /x {30B3B6C9-AEDF-42A1-B63E-C49E18A5728F} /qn /L*+ "%LOG%" > "%EXITFILE%"
msiexec.exe /x {30B3B6C9-AEDF-42A1-B63E-C49E18A5728F} /qn /L*+ "%LOG%"
echo exit_code=%ERRORLEVEL% >> "%EXITFILE%"
endlocal
