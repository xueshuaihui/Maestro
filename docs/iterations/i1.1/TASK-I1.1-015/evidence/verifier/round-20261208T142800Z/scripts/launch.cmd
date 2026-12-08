@echo off
rem Round 2 cold start. This script is launched by `cmd /c start "" launch.cmd`
rem so the client runs under a real shell (D-10). The redirection is applied to
rem the exe itself, which makes the client's stdout - and the daemon's inherited
rem stdout - land in the evidence log reliably.
cd /d "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-015\evidence\verifier\round-20261208T142800Z"
"C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe" >> "logs\client-stdout.log" 2>&1
echo exited %DATE% %TIME% >> logs\launch.marker
