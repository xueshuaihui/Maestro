# Recreated verbatim (original temp copy deleted during cleanup).
# Minimal: click "Run all scenarios" button, then exit immediately.
# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
btn=doc.ButtonControl(searchDepth=30, Name='Run all scenarios')
print('btn exists', btn.Exists(5,1))
btn.Click(simulateMove=False)
print('clicked', time.strftime('%H:%M:%S'))
