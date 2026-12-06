# -*- coding: utf-8 -*-
import sys, time, ctypes, os
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('exists', win.Exists(3,1))
if win.Exists(3,1):
    close = win.TitleBarControl(searchDepth=2).ButtonControl(searchDepth=3, Name='关闭')
    print('close exists', close.Exists(2,1))
    close.Click(simulateMove=False)
    time.sleep(3)
print('still exists', win.Exists(2,1))
os.system('powershell -NoProfile -Command "Get-Process maestro-spike-harness -ErrorAction SilentlyContinue | Select Id,HasExited | Format-List"')
# relaunch with WEBVIEW2 env
envset = 'set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--no-sandbox&& start "" "C:' + BS + 'Users' + BS + 'xuesh' + BS + 'AppData' + BS + 'Local' + BS + 'Maestro Spike Harness I0.1-009' + BS + 'maestro-spike-harness.exe"'
print('LAUNCH', envset)
os.system('cmd /c "' + envset + '"')
time.sleep(8)
win2=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('relaunched', win2.Exists(10,1), win2.ProcessId if win2.Exists(1,1) else None)
auto.Bitmap.FromControl(win2).ToFile(ROUND+BS+'screenshots'+BS+'04-harness-relaunched.png')
