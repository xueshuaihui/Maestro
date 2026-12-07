@echo off
setlocal
set "EXE=C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe"
set "LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261206T175543Z\logs\client-stdout.log"
echo launched_at_utc= > "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261206T175543Z\logs\client-launch-marker.txt"
"%EXE%" > "%LOG%" 2>&1
endlocal
