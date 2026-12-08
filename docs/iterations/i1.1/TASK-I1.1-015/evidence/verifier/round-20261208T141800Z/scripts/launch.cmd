@echo off
rem Shell-launched verification session (D-10): cmd forwards to the installed
rem client so WebView2 creates a real renderer, with stdout captured to evidence.
cd /d "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014\docs\iterations\i1.1\TASK-I1.1-015\evidence\verifier\round-20261208T141800Z"
start "" /b "C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe" > "logs\client-stdout.log" 2>&1
echo started %DATE% %TIME% > logs\launch.marker
