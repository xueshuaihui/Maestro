# -*- coding: utf-8 -*-
import sys
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()

# screenshot via module-level API
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\01-harness-initial.png")
print("shot ok, size:", img.Width, img.Height)

# find RootWebArea / DocumentControl
def walk(ctrl, depth, maxdepth):
    if depth > maxdepth: return
    try:
        print("  "*depth + f"[{ctrl.ControlTypeName}] Name={ctrl.Name!r} AutoId={ctrl.AutomationId!r} Class={ctrl.ClassName!r}")
    except Exception:
        print("  "*depth + "<err>"); return
    try:
        for ch in ctrl.GetChildren(): walk(ch, depth+1, maxdepth)
    except Exception: pass

# search deeper inside WRY_WEBVIEW
pane = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW')
if pane.Exists(3,1):
    walk(pane, 0, 14)
