@echo off
cd /d "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\scripts"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "reg_probe.ps1" > reg_probe.cmdlog.txt 2>&1
echo EXITCODE=%ERRORLEVEL% >> reg_probe.cmdlog.txt
