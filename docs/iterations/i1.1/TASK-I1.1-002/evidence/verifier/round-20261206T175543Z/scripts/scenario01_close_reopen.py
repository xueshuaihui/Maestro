import json
import time

import uiautomation as uia

from uia_helpers import now, observe, screenshot, walk


def collect(root, predicate):
    found = []
    stack = [root]
    while stack:
        item = stack.pop(0)
        try:
            if predicate(item):
                found.append(item)
            stack.extend(item.GetChildren())
        except Exception:
            pass
    return found


def app_window():
    candidates = collect(
        uia.GetRootControl(),
        lambda c: c.Name == "Maestro Desktop Client"
        and c.ControlType in (50032, 50033)
        and c.ClassName == "Tauri Window",
    )
    return candidates[0] if candidates else None


window = app_window()
assert window is not None, "app window not found before close"
old_pid = window.ProcessId
close_buttons = collect(
    window,
    lambda c: c.ControlType == 50000 and c.Name == "关闭",
)
assert close_buttons, "window close button not found"
close_buttons[0].Click()
deadline = time.monotonic() + 10.0
while time.monotonic() < deadline and app_window() is not None:
    time.sleep(0.2)
observe("scenario01 close", ["old_pid=%s" % old_pid, "window_gone=%s" % (app_window() is None), "closed_at_utc=%s" % now()])

t0 = time.monotonic()
uia.SendKeys("{WIN}")
time.sleep(0.9)
uia.SendKeys("Maestro Desktop Client", interval=0.02)
time.sleep(1.8)
suggestions = collect(
    uia.GetRootControl(),
    lambda c: "Maestro Desktop Client, 应用" in (c.Name or "") and "按右键查看选项" in (c.Name or ""),
)
assert suggestions, "app suggestion not found on reopen"
suggestions[0].Click()
deadline = time.monotonic() + 45.0
window = None
while time.monotonic() < deadline:
    window = app_window()
    if window is not None:
        break
    time.sleep(0.2)
assert window is not None, "app window not found after reopen"
reopen_window_ms = int((time.monotonic() - t0) * 1000)
raw = "\n".join(walk(window, max_depth=20, limit=2400))
ready = "Ready" in raw and "Loading…" not in raw
png = screenshot(window, "01-reopen-ready.png")
observe(
    "scenario01 reopen",
    [
        "new_pid=%s" % window.ProcessId,
        "reopen_to_window_ms=%d" % reopen_window_ms,
        "ready_visible=%s" % ready,
        "screenshot=%s" % png,
    ],
)
print("old_pid=%s new_pid=%s reopen_ms=%d ready=%s" % (old_pid, window.ProcessId, reopen_window_ms, ready))
