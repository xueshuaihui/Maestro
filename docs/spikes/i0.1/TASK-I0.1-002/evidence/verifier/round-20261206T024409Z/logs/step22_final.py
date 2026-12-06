# -*- coding: utf-8 -*-
import sys, ctypes, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"
user32 = ctypes.windll.user32

dlg = auto.ControlFromHandle(15730380)
dlg.SetActive()
ed = dlg.EditControl(searchDepth=2, AutomationId='1152')
r = ed.BoundingRectangle
# click near right end of text to place caret at end
auto.Click(r.right-40, (r.top+r.bottom)//2)
time.sleep(0.8)
auto.SendKeys('{Ctrl}a', interval=0.02, waitTime=1.0)
auto.SendKeys('{Delete}', waitTime=0.5)
img = auto.Bitmap.FromControl(dlg)
img.ToFile(ROUND + r"\screenshots\_debug-dlg-cleared.png")
auto.SendKeys(SPIKE_ROOT, interval=0.03, waitTime=1.0)
time.sleep(0.5)
img = auto.Bitmap.FromControl(dlg)
img.ToFile(ROUND + r"\screenshots\_debug-dlg-typed-final.png")
print("typed, screenshots saved")
