@echo off
rem Cold start of the installed client from its install directory, through the shell.
set "INST=C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client"
cd /d "%INST%"
echo LAUNCH_AT=%DATE% %TIME% > "%~dp0launch.out.txt"
echo CWD=%CD% >> "%~dp0launch.out.txt"
start "" "%INST%\maestro-desktop.exe"
echo START_RC=%ERRORLEVEL% >> "%~dp0launch.out.txt"
