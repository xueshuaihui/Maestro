@echo off
cd /d "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\scripts"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "procs2.ps1" -Out "%1" > "procs2_%1.cmdlog.txt" 2>&1
echo EXITCODE=%ERRORLEVEL% >> "procs2_%1.cmdlog.txt"
