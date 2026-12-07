@echo off
rem Register a one-shot interactive scheduled task that runs launch3.cmd, so the
rem client is started by the Task Scheduler service (interactive user session) rather
rem than as a child of the agent console/job.
set "SC=C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-014\evidence\e2e\scripts"
schtasks /create /tn "MaestroI1114Launch" /tr "cmd /c \"%SC%\launch3.cmd\"" /sc once /st 23:59 /f > "%SC%\schtasks.out.txt" 2>&1
echo CREATE_RC=%ERRORLEVEL% >> "%SC%\schtasks.out.txt"
schtasks /run /tn "MaestroI1114Launch" >> "%SC%\schtasks.out.txt" 2>&1
echo RUN_RC=%ERRORLEVEL% >> "%SC%\schtasks.out.txt"
