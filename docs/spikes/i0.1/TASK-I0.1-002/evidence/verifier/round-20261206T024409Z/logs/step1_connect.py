# -*- coding: utf-8 -*-
import sys, json
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"

win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
if not win.Exists(5, 1):
    print(json.dumps({"error": "window not found"})); sys.exit(1)
print("HWND:", win.NativeWindowHandle, "PID:", win.ProcessId, "ClassName:", win.ClassName)
win.SetActive()
win.SetFocus()

# initial screenshot of whole harness window
try:
    shot = win.Bitmap.FromControl(win)
    shot.ToFile(ROUND + r"\screenshots\01-harness-initial.png")
    print("initial screenshot saved")
except Exception as e:
    print("shot fail:", e)

# dump tree of RootWebArea, depth-limited
doc = None
def find_doc(w):
    for ch in w.GetChildren():
        if ch.ControlType == auto.ControlType.DocumentControl or (ch.Name and 'RootWebArea' in str(ch.AutomationId or '')):
            return ch
        r = find_doc(ch)
        if r: return r
    return None

# find Chrome Legacy Window pane then RootWebArea
def walk(ctrl, depth, maxdepth=8):
    if depth > maxdepth: return
    try:
        print("  "*depth + f"[{ctrl.ControlTypeName}] Name={ctrl.Name!r} AutoId={ctrl.AutomationId!r} Class={ctrl.ClassName!r}")
    except Exception as e:
        print("  "*depth + "<err>")
        return
    try:
        for ch in ctrl.GetChildren():
            walk(ch, depth+1, maxdepth)
    except Exception:
        pass

walk(win, 0, 6)
