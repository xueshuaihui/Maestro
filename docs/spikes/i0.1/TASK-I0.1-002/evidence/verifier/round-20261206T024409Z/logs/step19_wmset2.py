# -*- coding: utf-8 -*-
import sys, ctypes, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"
user32 = ctypes.windll.user32
user32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
WM_SETTEXT, BM_CLICK = 0x000C, 0x00F5

main = 15730380
ed = user32.GetDlgItem(main, 1152)
buf = ctypes.create_unicode_buffer(SPIKE_ROOT)
rc = user32.SendMessageW(ed, WM_SETTEXT, 0, ctypes.cast(ctypes.pointer(buf), ctypes.c_void_p).value or 0)  # LPARAM accepts int addr
print("settext rc:", rc)
time.sleep(0.3)
raw = ctypes.create_unicode_buffer(512)
user32.GetWindowTextW(ed, raw, 512)
print("raw edit:", repr(raw.value), flush=True)
btn = user32.GetDlgItem(main, 1)
user32.PostMessageW(btn, BM_CLICK, 0, 0)
time.sleep(2.5)

res = []
@ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
def cb(h, lp):
    cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h, cls, 256)
    b2 = ctypes.create_unicode_buffer(512); user32.GetWindowTextW(h, b2, 512)
    if cls.value == '#32770' and user32.IsWindowVisible(h) and 'spike root' in b2.value: res.append(h)
    return True
user32.EnumWindows(cb, 0)
print("dialogs after:", res, flush=True)

# check page root text
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')
texts = []
def grab(d):
    if d.ControlTypeName == 'TextControl' and d.Name: texts.append(d.Name)
    for ch in d.GetChildren(): grab(ch)
grab(content)
print("root text:", texts[4] if len(texts) > 4 else texts)
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\03-spike-root-set.png")
print("shot saved")
