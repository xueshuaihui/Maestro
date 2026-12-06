# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
BS = chr(92)
MANIFEST = BS.join(["C:", "Users", "xuesh", ".maestro", "worktrees", "maestro-i0.1-002",
                    "docs", "spikes", "i0.1", "TASK-I0.1-002", "client-scenario.yaml"])
print("manifest:", MANIFEST)
user32 = ctypes.windll.user32

h = 3147092
dlg = auto.ControlFromHandle(h)
dlg.SetActive()
# find the edit inside the filename combo (class Edit under ComboBoxEx32)
def find_edit(x):
    if x.ControlTypeName == 'EditControl' and x.ClassName == 'Edit': return x
    for ch in x.GetChildren():
        r = find_edit(ch)
        if r: return r
ed = None
pane = dlg.PaneControl(searchDepth=2, ClassName='ComboBoxEx32')
if pane.Exists(2,1):
    ed = pane.EditControl(searchDepth=3)
if not ed or not ed.Exists(2,1):
    ed = dlg.EditControl(searchDepth=8, AutomationId='1148')
print("edit:", ed.Exists(2,1), ed.BoundingRectangle)
r = ed.BoundingRectangle
auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
time.sleep(0.8)
auto.SendKeys('{BACK}' * 60, interval=0.005, waitTime=0.6)
auto.SendKeys(MANIFEST, interval=0.02, waitTime=1.0)
img = auto.Bitmap.FromControl(dlg)
img.ToFile(ROUND + r"\screenshots\_debug-manifest-typed.png")
print("typed")
# click 打开(O)
def find_btn(x):
    if x.ControlTypeName == 'ButtonControl' and '打开(O)' in (x.Name or ''): return x
    for ch in x.GetChildren():
        r = find_btn(ch)
        if r: return r
b = find_btn(dlg)
rb = b.BoundingRectangle
auto.Click((rb.left+rb.right)//2, (rb.top+rb.bottom)//2)
time.sleep(2.5)

def dialogs():
    res = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h2, lp):
        cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h2, cls, 256)
        buf = ctypes.create_unicode_buffer(512); user32.GetWindowTextW(h2, buf, 512)
        if cls.value == '#32770' and user32.IsWindowVisible(h2): res.append((h2, buf.value))
        return True
    user32.EnumWindows(cb, 0)
    return res
print("dialogs after:", dialogs())
