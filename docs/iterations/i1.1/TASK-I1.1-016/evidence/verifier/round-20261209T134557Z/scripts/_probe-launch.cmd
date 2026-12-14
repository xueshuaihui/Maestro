@echo off
setlocal
echo PROBE_LAUNCH_RAN > "C:\Users\xuesh\.maestro\worktrees\w-client-016c\docs\iterations\i1.1\TASK-I1.1-016\evidence\verifier\round-20261209T134557Z\logs\_probe-launch.txt"
set "EXE=C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe"
set "LOG=C:\Users\xuesh\.maestro\worktrees\w-client-016c\docs\iterations\i1.1\TASK-I1.1-016\evidence\verifier\round-20261209T134557Z\logs\client-diagnostic.log"
set "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222"
"%EXE%" >> "%LOG%" 2>&1
echo EXIT=%ERRORLEVEL% >> "C:\Users\xuesh\.maestro\worktrees\w-client-016c\docs\iterations\i1.1\TASK-I1.1-016\evidence\verifier\round-20261209T134557Z\logs\_probe-launch.txt"
endlocal
