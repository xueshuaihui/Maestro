# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')

# find all Run buttons with their row context
runs = []
def find(x):
    if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == 'Run':
        runs.append(x)
    for ch in x.GetChildren(): find(ch)
find(content)
print("run buttons:", len(runs))
r0 = runs[0].BoundingRectangle
print("first run rect:", r0)
auto.Click((r0.left+r0.right)//2, (r0.top+r0.bottom)//2)
print("clicked Run for scenario 01")
