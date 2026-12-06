# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')

btn = doc.ButtonControl(searchDepth=25, Name='Choose spike root…')
print("rect:", btn.BoundingRectangle)
pt = btn.GetClickablePoint()
print("clickable:", pt)
auto.MoveTo(pt[0], pt[1], waitTime=0.1)
auto.Click(pt[0], pt[1])
print("clicked at", pt)

for i in range(10):
    time.sleep(1)
    dlg = auto.WindowControl(searchDepth=1, ClassName='#32770')
    if dlg.Exists(1,1):
        print(f"dlg appeared after {i+1}s:", repr(dlg.Name))
        break
else:
    print("no dlg after 10s; top-level windows with harness pid / any dialog:")
    for w in auto.GetRootControl().GetChildren():
        print(f"  Name={w.Name!r} Class={w.ClassName!r} PID={w.ProcessId} Rect={w.BoundingRectangle}")
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\_debug-spikeroot-dialog.png")
