# -*- coding: utf-8 -*-
import sys, ctypes, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto
from ctypes import wintypes

user32 = ctypes.windll.user32
titles = []
@ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
def cb(hwnd, lparam):
    cls = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, cls, 256)
    buf = ctypes.create_unicode_buffer(512)
    user32.GetWindowTextW(hwnd, buf, 512)
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    vis = user32.IsWindowVisible(hwnd)
    owner = user32.GetWindow(hwnd, 4)  # GW_OWNER
    titles.append((hwnd, cls.value, buf.value, pid.value, vis, owner))
    return True
user32.EnumWindows(cb, 0)
for t in titles:
    if t[2] and ('spike' in t[2].lower() or 'choose' in t[2].lower() or t[1]=='#32770'):
        print(t)
print("---all visible:")
for t in titles:
    if t[4]:
        print(t)
