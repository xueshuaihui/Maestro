@echo off
setlocal
set "EV=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261207T123214Z"
taskkill /IM maestro-desktop.exe /F > "%EV%\logs\kill-app.txt" 2>&1
echo command=msiexec /x {8EBBA8A4-2A2B-40E3-BA5D-52118C0ECDFF} /qn /L*+ "%EV%\logs\uninstall-msi.log" > "%EV%\logs\uninstall-exit.txt"
msiexec.exe /x "{8EBBA8A4-2A2B-40E3-BA5D-52118C0ECDFF}" /qn /L*+ "%EV%\logs\uninstall-msi.log"
echo exit_code=%ERRORLEVEL% >> "%EV%\logs\uninstall-exit.txt"
endlocal
