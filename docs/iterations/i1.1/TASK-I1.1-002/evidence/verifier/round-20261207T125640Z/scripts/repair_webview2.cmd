@echo off
setlocal
set "EV=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261207T125640Z"
set "SETUP=C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.61\Installer\setup.exe"
echo command="%SETUP%" --silent --install --verbose-logging --log-file="%EV%\logs\webview2-repair-install.log" > "%EV%\logs\webview2-repair-exit.txt"
"%SETUP%" --silent --install --verbose-logging --log-file="%EV%\logs\webview2-repair-install.log"
echo exit_code=%ERRORLEVEL% >> "%EV%\logs\webview2-repair-exit.txt"
endlocal
