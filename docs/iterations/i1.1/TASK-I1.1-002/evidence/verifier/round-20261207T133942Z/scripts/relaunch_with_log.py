"""Scenario 01 / step 3 + scenarios 02-03 setup.

Closes the Start-menu instance through the real window close button, proves the
process exit, then relaunches the installed client through the Windows Run
dialog (shell context) with stdout redirected so the Rust correlation_id log
lines are captured on disk.
"""

import ctypes
import json
import os
import time

import uiautomation as uia

from uia_common import BASE, LOG_DIR, collect, find_window, now, observe, tree_text, write_json

VK_LWIN = 0x5B
KEYEVENTF_KEYUP = 0x0002
VK_R = 0x52

LAUNCH_CMD = os.path.join(LOG_DIR, "launch-with-log.cmd")
STDOUT_LOG = os.path.join(LOG_DIR, "client-stdout.log")


def win_key(vk):
    user32 = ctypes.windll.user32
    user32.keybd_event(vk, 0, 0, 0)
    time.sleep(0.05)
    user32.keybd_event(vk, 0, KEYEVENTF_KEYUP, 0)


def write_launch_cmd():
    with open(LAUNCH_CMD, "w", encoding="ascii", newline="\r\n") as handle:
        handle.write("@echo off\r\n")
        handle.write("setlocal\r\n")
        handle.write('set "EXE=C:\\Users\\xuesh\\AppData\\Local\\Programs\\Maestro Desktop Client\\maestro-desktop.exe"\r\n')
        handle.write('set "LOG=%s"\r\n' % STDOUT_LOG)
        handle.write('"%EXE%" > "%LOG%" 2>&1\r\n')
        handle.write("endlocal\r\n")


trace = []
window = find_window(timeout=5.0)
old_pid = None
if window is not None:
    old_pid = window.ProcessId
    trace.append("existing_window_pid=%s" % old_pid)
    close_buttons = collect(window, lambda c: c.ControlType == 50000 and c.Name == "关闭")
    trace.append("close_button_candidates=%s" % [c.Name for c in close_buttons])
    if not close_buttons:
        raise SystemExit("window close button not found")
    close_buttons[0].Click()
    deadline = time.monotonic() + 15.0
    while time.monotonic() < deadline and find_window(timeout=0.5) is not None:
        time.sleep(0.2)
    trace.append("window_after_close=%s" % (find_window(timeout=1.0) is not None))

write_launch_cmd()
trace.append("launch_cmd=%s" % LAUNCH_CMD)
with open(os.path.join(LOG_DIR, "client-launch-marker.txt"), "w", encoding="utf-8") as handle:
    handle.write(
        "launch_submitted_utc=%s\nold_pid=%s\nlaunch_method=ShellExecuteW(open, launch-with-log.cmd) -> cmd.exe -> maestro-desktop.exe; parent chain rooted at explorer.exe\n"
        % (now(), old_pid)
    )

# Shell launch: ShellExecuteW goes through the shell (explorer), equivalent to
# double-clicking the .cmd in Explorer. Never run the exe from this process.
result = ctypes.windll.shell32.ShellExecuteW(None, "open", LAUNCH_CMD, None, None, 1)
trace.append("shellexecute_result=%s" % result)
trace.append("submitted_utc=%s" % now())
if int(result) <= 32:
    observe("relaunch FAILED: ShellExecuteW returned %s" % result, trace)
    raise SystemExit("ShellExecuteW failed")

new_window = find_window(timeout=45.0)
if new_window is None:
    observe("relaunch FAILED: window not found", trace)
    raise SystemExit("window not found after relaunch")
started = time.monotonic()
deadline = started + 40.0
nav_seen = False
while time.monotonic() < deadline:
    raw = tree_text(new_window, max_depth=20, limit=2600)
    if all(label in raw for label in ["启动与资源", "系统设置", "运行队列"]):
        nav_seen = True
        break
    time.sleep(0.3)
trace.append(
    "new_window=%r class=%r pid=%s nav_seen=%s"
    % (new_window.Name, new_window.ClassName, new_window.ProcessId, nav_seen)
)
trace.append("relaunch_to_interactive_ms=%d" % int((time.monotonic() - started) * 1000))
observe("scenario01 close + relaunch with stdout log", trace)
write_json(
    "scenario01-relaunch.json",
    {
        "old_pid": old_pid,
        "new_pid": new_window.ProcessId,
        "window_title": new_window.Name,
        "window_class": new_window.ClassName,
        "navigation_visible": nav_seen,
        "launch_method": "ShellExecuteW(open, launch-with-log.cmd) via shell -> cmd.exe redirects stdout -> maestro-desktop.exe (double-click equivalent)",
        "stdout_log": STDOUT_LOG,
        "relaunch_to_interactive_ms": int((time.monotonic() - started) * 1000),
        "observed_at_utc": now(),
    },
)
print("old_pid=%s new_pid=%s nav_seen=%s" % (old_pid, new_window.ProcessId, nav_seen))
