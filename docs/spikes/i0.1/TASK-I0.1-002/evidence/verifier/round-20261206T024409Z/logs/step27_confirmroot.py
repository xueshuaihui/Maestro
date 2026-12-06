# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
user32 = ctypes.windll.user32

def dialogs():
    res = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h, lp):
        cls = ctypes.create_unicode_buffer(256); user32.GetClassNameW(h, cls, 256)
        buf = ctypes.create_unicode_buffer(512); user32.GetWindowTextW(h, buf, 512)
        if cls.value == '#32770' and user32.IsWindowVisible(h) and 'spike root' in buf.value: res.append(h)
        return True
    user32.EnumWindows(cb, 0)
    return res

dlg = auto.ControlFromHandle(15730380)
def find_btn(x):
    if x.ControlTypeName == 'ButtonControl' and '选择文件夹' in (x.Name or ''): return x
    for ch in x.GetChildren():
        r = find_btn(ch)
        if r: return r
b = find_btn(dlg)
r = b.BoundingRectangle
auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
time.sleep(2.5)
print("dialogs after confirm:", dialogs())

win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')
texts = []
def grab(d):
    if d.ControlTypeName == 'TextControl' and d.Name: texts.append(d.Name)
    for ch in d.GetChildren(): grab(ch)
grab(content)
for t in texts[:8]: print("TEXT:", t)
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\03-spike-root-set.png")
print("saved")
