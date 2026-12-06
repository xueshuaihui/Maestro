# -*- coding: utf-8 -*-
import sys, ctypes, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"
user32 = ctypes.windll.user32

def find_dlg():
    hwnd = user32.FindWindowW("#32770", None)
    # iterate to find the one with matching title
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

hwnd = find_dlg()
print("dlg hwnd:", hwnd)
if not hwnd:
    sys.exit("dialog not open")
dlg = auto.ControlFromHandle(hwnd)
print("ctrl:", dlg.ControlTypeName, repr(dlg.Name))

def dump(d, depth=0, maxd=8):
    if depth > maxd: return
    try:
        print("  "*depth + f"[{d.ControlTypeName}] Name={d.Name!r} AutoId={d.AutomationId!r} Class={d.ClassName!r}")
    except Exception: return
    try:
        for ch in d.GetChildren(): dump(ch, depth+1, maxd)
    except Exception: pass
dump(dlg)

# find the filename edit (usually AutomationId 1001 under ComboBox)
edits = []
def find_edit(d):
    if d.ControlTypeName in ('EditControl','ComboBoxControl'):
        edits.append(d)
    for ch in d.GetChildren(): find_edit(ch)
find_edit(dlg)
print("edits found:", [(e.ControlTypeName, e.AutomationId, e.Name) for e in edits])
