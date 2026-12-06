import time

import uiautomation as uia

from uia_helpers import observe, screenshot, walk

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000)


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


# Navigate back to diagnostics from the run-queue page.
nav_items = collect(WINDOW, lambda c: c.ControlType == 50011 and c.Name == "运行队列")
if nav_items:
    pass
diagnostics = collect(WINDOW, lambda c: c.ControlType == 50000 and c.Name == "Dev / Diagnostics")
assert diagnostics, "Dev / Diagnostics button not found"
diagnostics[0].Click()
time.sleep(0.8)
buttons = collect(WINDOW, lambda c: c.ControlType == 50000 and c.Name == "Show Loading")
assert buttons, "Show Loading button not found"
buttons[0].Click()
png = screenshot(WINDOW, "02-loading-attempt.png")
raw = "\n".join(walk(WINDOW, max_depth=22, limit=3200))
observe(
    "scenario02 loading screenshot attempt",
    [
        "note=UIA may not observe transient loading; this PNG is an attempt artifact, not proof",
        "loading_text_present_after_capture=%s" % ("Loading…" in raw),
        "screenshot=%s" % png,
    ],
)
print("screenshot=%s loading_after=%s" % (png, "Loading…" in raw))
