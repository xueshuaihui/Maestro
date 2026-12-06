# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
btn = doc.ButtonControl(searchDepth=30, Name='Clear loaded manifest')
if btn.Exists(3,1):
    pt = btn.GetClickablePoint()
    auto.Click(pt[0], pt[1])
    print("cleared manifest")
time.sleep(2)
# back to Scenario Loader page
nav = doc.GroupControl(searchDepth=6, ClassName='nav-rail')
b = nav.ButtonControl(searchDepth=3, Name='Scenario Loader')
b.Click(simulateMove=False); time.sleep(1.5)
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\10-harness-final-state.png")
print("final shot saved")
