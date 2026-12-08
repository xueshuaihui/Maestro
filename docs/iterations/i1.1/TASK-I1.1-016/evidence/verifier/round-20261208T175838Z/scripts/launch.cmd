@echo off
setlocal
set "EXE=C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe"
set "LOG=C:\Users\xuesh\.maestro\worktrees\w-client-016\docs\iterations\i1.1\TASK-I1.1-016\evidence\verifier\round-20261208T175838Z\logs\client-stdout.log"
set "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222"
rem Direct invocation is deliberate: redirection applies to the GUI child.
rem This .cmd is itself launched outside the agent tree via explorer.exe.
"%EXE%" >> "%LOG%" 2>&1
endlocal
