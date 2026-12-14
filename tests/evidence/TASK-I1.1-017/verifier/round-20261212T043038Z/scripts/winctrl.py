"""Resolve the Maestro Desktop Client window by Win32 HWND (UIA root search
by Name is unreliable for the Tauri window in this environment)."""
import ctypes
import time

import uiautomation as auto

TITLE = "Maestro Desktop Client"
CLASS = "Tauri Window"


def hwnd():
    u = ctypes.windll.user32
    h = u.FindWindowW(CLASS, TITLE)
    if not h:
        h = u.FindWindowW(None, TITLE)
    return h


def get_window(timeout=5.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        h = hwnd()
        if h:
            try:
                c = auto.ControlFromHandle(h)
                if c and c.Name:
                    return c
            except Exception:
                pass
        time.sleep(0.2)
    raise SystemExit("window not found")
