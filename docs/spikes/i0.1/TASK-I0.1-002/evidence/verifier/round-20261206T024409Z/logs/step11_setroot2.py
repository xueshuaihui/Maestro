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
print("dlg hwnd:", hwnd)
if not hwnd: sys.exit("dialog gone")
dlg = auto.ControlFromHandle(hwnd)
dlg.SetActive()
edit = dlg.EditControl(searchDepth=3, AutomationId='1152')
print("edit found:", edit.Exists(3,1))
edit.GetValuePattern().SetValue(SPIKE_ROOT)
time.sleep(0.5)
print("edit value now:", edit.GetValuePattern().Value)
btn = dlg.ButtonControl(searchDepth=3, AutomationId='1')  # 选择文件夹
btn.Click(simulateMove=False)
time.sleep(2)
# verify dialog closed
print("dlg still open:", find_dlg_hwnd() is not None)

# verify page shows new root
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')
texts = []
def grab(d):
    if d.ControlTypeName == 'TextControl' and d.Name:
        texts.append(d.Name)
    for ch in d.GetChildren(): grab(ch)
grab(content)
for t in texts[:15]:
    print("TEXT:", t)
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\03-spike-root-set.png")
print("screenshot saved")
