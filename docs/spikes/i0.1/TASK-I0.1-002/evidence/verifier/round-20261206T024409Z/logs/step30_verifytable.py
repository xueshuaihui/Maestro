# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
time.sleep(1)
content = doc.GroupControl(searchDepth=6, ClassName='content')
texts = []
def grab(d):
    if d.ControlTypeName in ('TextControl','ButtonControl','ListItemControl','TableControl','GroupControl','HeaderControl') and d.Name:
        texts.append((d.ControlTypeName, d.Name))
    for ch in d.GetChildren(): grab(ch)
grab(content)
for t in texts[:60]: print(t)
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\04-manifest-loaded-table.png")
print("saved")
