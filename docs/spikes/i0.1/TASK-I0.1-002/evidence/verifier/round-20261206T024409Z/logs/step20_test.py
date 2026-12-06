# -*- coding: utf-8 -*-
import sys, ctypes, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"
user32 = ctypes.windll.user32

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

def dismiss_errors():
    changed = False
    for h in find_dlg_hwnd():
        d = auto.ControlFromHandle(h)
        def find(x):
            if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == '确定': return x
            for ch in x.GetChildren():
                r = find(ch)
                if r: return r
        ok = find(d)
        if ok:
            r = ok.BoundingRectangle
            auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
            time.sleep(1); changed = True
    return changed

dismiss_errors()
dlgs = [h for h in find_dlg_hwnd() if user32.GetDlgItem(h, 1152)]
print("main dlgs:", dlgs)
dlg = auto.ControlFromHandle(dlgs[0])
dlg.SetActive()

# enumerate ALL edits in dialog with raw text
edits = []
def walk(x):
    if x.ControlTypeName == 'EditControl':
        edits.append(x)
    for ch in x.GetChildren(): walk(ch)
walk(dlg)
for e in edits:
    raw = ctypes.create_unicode_buffer(512)
    user32.GetWindowTextW(e.NativeWindowHandle, raw, 512)
    print("edit hwnd:", e.NativeWindowHandle, "AutoId:", e.AutomationId, "raw:", repr(raw.value))

ed = dlg.EditControl(searchDepth=2, AutomationId='1152')
print("visible edit hwnd:", ed.NativeWindowHandle)
ed.SetFocus(); time.sleep(0.5)
auto.SendKeys('{Ctrl}a{Delete}', waitTime=0.5)
auto.SendKeys(SPIKE_ROOT, waitTime=0.5)
time.sleep(0.5)
for e in edits:
    raw = ctypes.create_unicode_buffer(512)
    user32.GetWindowTextW(e.NativeWindowHandle, raw, 512)
    print("after typing, edit hwnd:", e.NativeWindowHandle, "raw:", repr(raw.value))
