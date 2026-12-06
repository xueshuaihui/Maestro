# -*- coding: utf-8 -*-
import sys, ctypes, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"
user32 = ctypes.windll.user32

def find_dlg_hwnd():
    res = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h, lp):
        cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h, cls, 256)
        buf = ctypes.create_unicode_buffer(512); user32.GetWindowTextW(h, buf, 512)
        if cls.value == '#32770' and user32.IsWindowVisible(h) and 'spike root' in buf.value:
            res.append(h)
        return True
    user32.EnumWindows(cb, 0)
    return res[0] if res else None

hwnd = find_dlg_hwnd()
print("hwnd:", hwnd)
time.sleep(2)
dlg = auto.ControlFromHandle(hwnd)
def dump(d, depth=0, maxd=3):
    if depth > maxd: return
    try: print("  "*depth + f"[{d.ControlTypeName}] Name={d.Name!r} AutoId={d.AutomationId!r} Class={d.ClassName!r}")
    except Exception: return
    try:
        for ch in d.GetChildren(): dump(ch, depth+1, maxd)
    except Exception: pass
dump(dlg)
edit = dlg.EditControl(searchDepth=6, AutomationId='1152')
print("edit exists:", edit.Exists(5,1))
if edit.Exists(2,1):
    edit.SetFocus(); time.sleep(0.3)
    auto.SendKeys('{Ctrl}a', waitInterval=0.1)
    auto.SendKeys('{Delete}', waitInterval=0.1)
    auto.SendKeys(SPIKE_ROOT, waitInterval=0.05)
    time.sleep(0.3)
    print("edit value:", edit.GetValuePattern().Value)
    img = auto.Bitmap.FromControl(dlg)
    img.ToFile(ROUND + r"\screenshots\_debug-rootdlg-typed3.png")
    btn = dlg.ButtonControl(searchDepth=6, AutomationId='1')
    r = btn.BoundingRectangle
    auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
    time.sleep(2)
    print("dlg open after confirm:", find_dlg_hwnd() is not None)
