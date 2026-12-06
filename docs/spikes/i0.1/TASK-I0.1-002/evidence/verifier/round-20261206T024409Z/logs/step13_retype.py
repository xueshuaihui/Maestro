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
dlg = auto.ControlFromHandle(hwnd)

# 1) dismiss error popup if present (child #32770 with 确定)
for w in dlg.GetChildren():
    print("child:", w.ControlTypeName, repr(w.Name), w.ClassName)
    for b in w.ButtonControl(searchDepth=6).FromParent() if False else []:
        pass

# error dialog is separate top-level; find any visible #32770 child of our dlg via EnumChildWindows? error box is owned by dlg
errs = []
@ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
def cb2(h, lp):
    cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h, cls, 256)
    buf = ctypes.create_unicode_buffer(256); user32.GetWindowTextW(h, buf, 256)
    if user32.IsWindowVisible(h) and h != hwnd:
        errs.append((h, cls.value, buf.value))
    return True
user32.EnumWindows(cb2, 0)
for e in errs:
    if e[2]:
        print("visible titled window:", e)

# click 确定 on any error popup
err_hwnd = None
@ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
def cb3(h, lp):
    global err_hwnd
    buf = ctypes.create_unicode_buffer(256); user32.GetWindowTextW(h, buf, 256)
    cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h, cls, 256)
    if user32.IsWindowVisible(h) and '文件夹名无效' in buf.value:
        err_hwnd = h
    return True
user32.EnumWindows(cb3, 0)
print("err hwnd:", err_hwnd)
if err_hwnd:
    ed = auto.ControlFromHandle(err_hwnd)
    ok_btn = ed.ButtonControl(searchDepth=5)
    if ok_btn.Exists(2,1):
        r = ok_btn.BoundingRectangle
        auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
        time.sleep(0.8)
print("error dismissed")

# 2) retype path with keyboard
dlg.SetActive()
edit = dlg.EditControl(searchDepth=3, AutomationId='1152')
edit.SetFocus()
time.sleep(0.3)
auto.SendKeys('{Ctrl}a', waitInterval=0.1)
auto.SendKeys('{Delete}', waitInterval=0.1)
auto.SendKeys(SPIKE_ROOT, waitInterval=0.05)
time.sleep(0.3)
print("edit value:", edit.GetValuePattern().Value)
img = auto.Bitmap.FromControl(dlg)
img.ToFile(ROUND + r"\screenshots\_debug-rootdlg-typed.png")
# 3) click 选择文件夹 by coords
btn = dlg.ButtonControl(searchDepth=3, AutomationId='1')
r = btn.BoundingRectangle
auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
time.sleep(2)
print("dlg open after confirm:", find_dlg_hwnd() is not None)
