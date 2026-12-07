"""Robust final close: bring the window to the foreground, then real mouse
click the title-bar close button (in case the UIA click landed on an upper
window when the app was not foregrounded)."""

import ctypes
import time

import uiautomation as uia

from uia_common import collect, find_window, now, observe, write_json

window = find_window(timeout=5.0)
payload = {"step": "final-close-robust", "observed_at_utc": now()}
if window is None:
    payload["window_present"] = False
else:
    payload["window_present"] = True
    payload["pid"] = window.ProcessId
    try:
        window.SetActive()
    except Exception as exc:
        payload["setactive_error"] = str(exc)
    hwnd = window.NativeWindowHandle
    user32 = ctypes.windll.user32
    user32.ShowWindow(hwnd, 9)  # SW_RESTORE
    user32.SetForegroundWindow(hwnd)
    time.sleep(0.8)
    # Real mouse click on the title-bar close button (top-right of window rect)
    rect = window.BoundingRectangle
    x = int(rect.right) - 22
    y = int(rect.top) + 16
    user32.SetCursorPos(x, y)
    time.sleep(0.2)
    user32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.05)
    user32.mouse_event(0x0004, 0, 0, 0, 0)
    payload["clicked_at"] = [x, y]
    deadline = time.monotonic() + 25.0
    while time.monotonic() < deadline and find_window(timeout=0.5) is not None:
        time.sleep(0.3)
    payload["window_gone"] = find_window(timeout=1.2) is None
payload["closed_at_utc"] = now()
write_json("cleanup-close.json", payload)
observe("final close robust", [str(payload)])
print(payload)
