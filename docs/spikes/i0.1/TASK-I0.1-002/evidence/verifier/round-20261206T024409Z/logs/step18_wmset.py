# -*- coding: utf-8 -*-
import sys, ctypes, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"
user32 = ctypes.windll.user32
WM_SETTEXT, WM_COMMAND, BM_CLICK = 0x000C, 0x0111, 0x00F5

def find_dlg_hwnd():
    res = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h, lp):
        cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h, cls, 256)
        buf = ctypes.create_unicode_buffer(512); user32.GetWindowTextW(h, buf, 512)
        if cls.value == '#32770' and user32.IsWindowVisible(h) and 'spike root' in buf.value: res.append(h)
        return True
    user32.EnumWindows(cb, 0)
    return res

# 1) dismiss error taskdialogs (children/owned with TaskDialog content)
for h in find_dlg_hwnd():
    d = auto.ControlFromHandle(h)
    def find_ok(x):
        if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == '确定': return x
        for ch in x.GetChildren():
            r = find_ok(ch)
            if r: return r
        return None
    ok = find_ok(d)
    if ok:
        r = ok.BoundingRectangle
        auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
        print("dismissed error on", h)
        time.sleep(1)

dlgs = find_dlg_hwnd()
print("remaining dialogs:", dlgs, flush=True)
if not dlgs: sys.exit("all closed")
main = dlgs[-1] if len(dlgs) > 1 else dlgs[0]
# pick the one that has the edit (GetDlgItem 1152 exists)
main = None
for h in dlgs:
    if user32.GetDlgItem(h, 1152): main = h
print("main:", main)

# 2) set text directly
ed = user32.GetDlgItem(main, 1152)
print("edit hwnd:", ed)
s = ctypes.create_unicode_buffer(SPIKE_ROOT)
print("settext:", user32.SendMessageW(ed, WM_SETTEXT, 0, ctypes.addressof(s))) 
time.sleep(0.3)
raw = ctypes.create_unicode_buffer(512)
user32.GetWindowTextW(ed, raw, 512)
print("raw edit:", repr(raw.value), flush=True)

# 3) click 选择文件夹 via WM_COMMAND IDOK
btn = user32.GetDlgItem(main, 1)
print("btn hwnd:", btn)
user32.PostMessageW(btn, BM_CLICK, 0, 0)
time.sleep(2.5)
print("dialogs after confirm:", find_dlg_hwnd(), flush=True)
