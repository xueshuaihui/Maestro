@echo off
setlocal
echo === uninstall start %DATE% %TIME% ===
start /wait "" msiexec.exe /x {2B1E0261-F5F7-4D59-BA0A-590C0A840C54} /qn /norestart
echo uninstall_exit=%errorlevel%
endlocal
