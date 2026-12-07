@echo off
rem Launch the installed client through the interactive shell, with the WebView2
rem remote-debugging switch in its environment so a DevTools-equivalent DOM read is
rem possible. explorer.exe executes this .cmd via ShellExecute, so cmd.exe (and the
rem client it starts) are NOT children of the agent console/job.
set "INST=C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client"
set "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222"
cd /d "%INST%"
echo LAUNCH3_AT=%DATE% %TIME% > "%~dp0launch3.out.txt"
echo WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=%WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS% >> "%~dp0launch3.out.txt"
start "" "%INST%\maestro-desktop.exe"
echo START_RC=%ERRORLEVEL% >> "%~dp0launch3.out.txt"
