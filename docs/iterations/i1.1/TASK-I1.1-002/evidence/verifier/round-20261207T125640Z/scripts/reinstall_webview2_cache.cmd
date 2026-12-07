@echo off
setlocal
set "EV=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261207T125640Z"
set "SETUP=C:\Program Files (x86)\Microsoft\EdgeUpdate\Download\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}\158.0.4370.61\MicrosoftEdge_X64_158.0.4370.61_158.0.4370.45.exe"
echo command="%SETUP%" /silent /install --verbose-logging --log-file="%EV%\logs\webview2-cache-reinstall.log" > "%EV%\logs\webview2-cache-reinstall-exit.txt"
"%SETUP%" /silent /install --verbose-logging --log-file="%EV%\logs\webview2-cache-reinstall.log"
echo exit_code=%ERRORLEVEL% >> "%EV%\logs\webview2-cache-reinstall-exit.txt"
endlocal
