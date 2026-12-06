# -*- coding: utf-8 -*-
import sys, time, json
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()

pane = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW')
doc = pane.DocumentControl(searchDepth=15, AutomationId='RootWebArea')
print("doc found:", doc.Exists(5,1))

nav = doc.GroupControl(searchDepth=6, ClassName='nav-rail')
btn = nav.ButtonControl(searchDepth=3, Name='Scenario Loader')
print("btn found:", btn.Exists(3,1), btn.ClassName)
btn.Click(simulateMove=False)
time.sleep(1.5)

img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\02-scenario-loader-page.png")
print("loader page screenshot saved")

def walk(ctrl, depth, maxdepth):
    if depth > maxdepth: return
    try:
        print("  "*depth + f"[{ctrl.ControlTypeName}] Name={ctrl.Name!r} AutoId={ctrl.AutomationId!r} Class={ctrl.ClassName!r}")
    except Exception:
        print("  "*depth + "<err>"); return
    try:
        for ch in ctrl.GetChildren(): walk(ch, depth+1, maxdepth)
    except Exception: pass

content = doc.GroupControl(searchDepth=6, ClassName='content')
walk(content, 0, 14)
