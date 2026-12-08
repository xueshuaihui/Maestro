@echo off
setlocal
set "EXE=C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe"
set "LOG=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-015\evidence\verifier\round-20261208T134230Z\logs\client-stdout.log"
set "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222"
rem Direct invocation (not START) is required: START's redirection applies to
rem the START builtin, not to the spawned GUI process. This cmd is itself
rem forwarded by explorer.exe, so the child still escapes the agent process tree.
"%EXE%" >> "%LOG%" 2>&1
endlocal
