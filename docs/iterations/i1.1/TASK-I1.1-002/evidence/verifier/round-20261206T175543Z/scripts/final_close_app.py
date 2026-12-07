import time

import uiautomation as uia

from uia_helpers import observe, now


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


window = None
for _ in range(20):
    candidates = collect(
        uia.GetRootControl(),
        lambda c: c.Name == "Maestro Desktop Client"
        and c.ControlType in (50032, 50033)
        and c.ClassName == "Tauri Window",
    )
    if candidates:
        window = candidates[0]
        break
    time.sleep(0.2)
assert window is not None, "app window not found for final close"
pid = window.ProcessId
close_buttons = collect(window, lambda c: c.ControlType == 50000 and c.Name == "关闭")
assert close_buttons, "window close button not found"
close_buttons[0].Click()
deadline = time.monotonic() + 12.0
while time.monotonic() < deadline:
    still = collect(
        uia.GetRootControl(),
        lambda c: c.Name == "Maestro Desktop Client"
        and c.ControlType in (50032, 50033)
        and c.ClassName == "Tauri Window",
    )
    if not still:
        break
    time.sleep(0.2)
observe("final app close", ["pid=%s" % pid, "closed_at_utc=%s" % now(), "window_gone=%s" % (not still)])
print("closed_pid=%s window_gone=%s" % (pid, not still))
