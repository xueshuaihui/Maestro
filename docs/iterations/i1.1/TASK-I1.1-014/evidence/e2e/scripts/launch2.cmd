@echo off
rem Launch through the interactive shell (explorer singleton) so the client is NOT a
rem child of this console/job: explorer forwards the request to the running shell.
set "INST=C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client"
set "EXE=%INST%\maestro-desktop.exe"
echo SHELL_LAUNCH_AT=%DATE% %TIME% > "%~dp0launch2.out.txt"
explorer.exe "%EXE%"
echo EXPLORER_RC=%ERRORLEVEL% >> "%~dp0launch2.out.txt"
