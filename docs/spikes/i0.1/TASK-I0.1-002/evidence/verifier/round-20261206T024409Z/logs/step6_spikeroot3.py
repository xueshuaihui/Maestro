# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')

btn = doc.ButtonControl(searchDepth=25, Name='Choose spike root…')
btn.Click(simulateMove=False)
time.sleep(3)

# enumerate all top-level windows of harness pid and #32770 anywhere
print("--- #32770 windows:")
for w in auto.GetRootControl().GetChildren():
    try:
        print(f"  [{w.ControlTypeName}] Name={w.Name!r} Class={w.ClassName!r} PID={w.ProcessId}")
    except Exception: pass
