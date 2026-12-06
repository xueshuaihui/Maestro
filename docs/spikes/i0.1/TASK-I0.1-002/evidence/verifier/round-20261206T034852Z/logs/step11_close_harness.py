# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('exists',win.Exists(3,1))
if win.Exists(3,1):
    tb=win.TitleBarControl(searchDepth=2)
    b=tb.ButtonControl(searchDepth=3, Name='关闭')
    print('close btn',b.Exists(2,1))
    b.Click(simulateMove=False)
    time.sleep(3)
print('still exists',win.Exists(2,1))
