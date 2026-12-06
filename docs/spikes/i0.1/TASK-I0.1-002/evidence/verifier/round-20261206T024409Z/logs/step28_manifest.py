# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
BS = chr(92)
MANIFEST = BS.join(["C:", "Users", "xuesh", ".maestro", "worktrees", "maestro-i0.1-002",
                    "docs", "spikes", "i0.1", "TASK-I0.1-002", "client-scenario.yaml"])
user32 = ctypes.windll.user32

win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
btn = doc.ButtonControl(searchDepth=25, Name='Choose manifest…')
btn.Click(simulateMove=False)
time.sleep(2.5)

def dialogs():
    res = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h, lp):
        cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h, cls, 256)
        buf = ctypes.create_unicode_buffer(512); user32.GetWindowTextW(h, buf, 512)
        if cls.value == '#32770' and user32.IsWindowVisible(h): res.append((h, buf.value))
        return True
    user32.EnumWindows(cb, 0)
    return res

dlgs = dialogs()
print("dialogs:", dlgs)
h = dlgs[0][0] if dlgs else None
if not h: sys.exit("no dialog")
dlg = auto.ControlFromHandle(h)
img = auto.Bitmap.FromControl(dlg)
img.ToFile(ROUND + r"\screenshots\_debug-manifest-dlg.png")
def dump(x, depth=0, maxd=3):
    if depth > maxd: return
    try: print("  "*depth + f"[{x.ControlTypeName}] Name={x.Name!r} AutoId={x.AutomationId!r} Class={x.ClassName!r}")
    except Exception: return
    try:
        for ch in x.GetChildren(): dump(ch, depth+1, maxd)
    except Exception: pass
dump(dlg)
