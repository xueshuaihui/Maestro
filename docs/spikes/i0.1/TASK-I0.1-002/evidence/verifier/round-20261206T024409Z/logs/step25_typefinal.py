# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"

dlg = auto.ControlFromHandle(15730380)
dlg.SetActive(); time.sleep(0.3)
ed = dlg.EditControl(searchDepth=2, AutomationId='1152')
r = ed.BoundingRectangle
auto.Click(r.right-30, (r.top+r.bottom)//2)
time.sleep(0.8)
auto.SendKeys(SPIKE_ROOT, interval=0.02, waitTime=1.0)
time.sleep(0.5)
desktop = auto.GetRootControl()
rd = dlg.BoundingRectangle
img = auto.Bitmap.FromControl(desktop, x=rd.left, y=rd.top, width=rd.width(), height=rd.height())
img.ToFile(ROUND + r"\screenshots\_debug-min-typed.png")
print("typed + saved")
