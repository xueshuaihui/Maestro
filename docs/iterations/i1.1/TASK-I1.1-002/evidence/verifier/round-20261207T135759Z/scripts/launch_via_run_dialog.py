"""Launch the installed client through the shell-owned Run dialog.

The Run dialog belongs to explorer.exe, so the resulting cmd.exe -> app chain is
rooted at the Windows shell (same class of launch context as a Start-menu tile
click). Launching the exe from this agent process is what produces a WebView2
window without a renderer, so it is deliberately not done here.
"""

import os
import time

import uiautomation as uia

from uia_common import LOG_DIR, find_window, now, observe, tree_text, write_json

LAUNCH_CMD = os.path.join(LOG_DIR, "launch-with-log.cmd")
COMMAND = 'cmd.exe /c "%s"' % LAUNCH_CMD

run = uia.WindowControl(Name="运行", ClassName="#32770")
if not run.Exists(3, 500):
    import ctypes

    u32 = ctypes.windll.user32
    VK_LWIN, VK_R, UP = 0x5B, 0x52, 0x0002
    u32.keybd_event(VK_LWIN, 0, 0, 0)
    time.sleep(0.08)
    u32.keybd_event(VK_R, 0, 0, 0)
    time.sleep(0.08)
    u32.keybd_event(VK_R, 0, UP, 0)
    time.sleep(0.08)
    u32.keybd_event(VK_LWIN, 0, UP, 0)
    time.sleep(1.5)
assert run.Exists(3, 500), "Run dialog not found"

run.SetFocus()
time.sleep(0.3)
uia.SendKeys(COMMAND, interval=0.005)
time.sleep(0.5)
uia.SendKeys("{ENTER}")
submitted = now()

window = find_window(timeout=45.0)
if window is None:
    observe("relaunch via Run dialog FAILED", ["command=%s" % COMMAND, "utc=%s" % submitted])
    raise SystemExit("window not found")
started = time.monotonic()
raw = ""
for _ in range(150):
    raw = tree_text(window, max_depth=20, limit=2600)
    if all(label in raw for label in ["启动与资源", "系统设置", "运行队列"]):
        break
    time.sleep(0.3)
ready_ms = int((time.monotonic() - started) * 1000)
texts = len([line for line in raw.splitlines() if "name=" in line and "name=''" not in line])

payload = {
    "launch_method": "shell-owned Run dialog (Win+R, explorer.exe pid owner) -> cmd.exe /c launch-with-log.cmd -> maestro-desktop.exe",
    "command": COMMAND,
    "submitted_utc": submitted,
    "window_title": window.Name,
    "window_class": window.ClassName,
    "window_pid": window.ProcessId,
    "nav_ready_after_launch_ms": ready_ms,
    "uia_text_count": texts,
    "observed_at_utc": now(),
}
write_json("scenario01-relaunch.json", payload)
observe("relaunch via shell Run dialog", [str(payload)])
print("pid=%s nav_ready_ms=%d text_count=%d" % (window.ProcessId, ready_ms, texts))
