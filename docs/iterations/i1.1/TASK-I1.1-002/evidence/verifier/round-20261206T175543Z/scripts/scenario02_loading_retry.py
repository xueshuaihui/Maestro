import io
import json
import os
import time

import uiautomation as uia

from uia_helpers import BASE, now, observe, screenshot, walk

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


def button(name):
    items = collect(WINDOW, lambda c: c.ControlType == 50000 and c.Name == name)
    assert items, name
    return items[0]


def loading_control():
    return uia.TextControl(searchFromControl=WINDOW, Name="Loading…", searchInterval=0.01)


attempts = []
for attempt in range(5):
    before = time.perf_counter()
    button("Show Loading").Click()
    found = None
    for _ in range(40):
        candidate = loading_control()
        if candidate.Exists(0, 50):
            found = candidate
            break
        time.sleep(0.01)
    detected_ms = int((time.perf_counter() - before) * 1000)
    if found is not None:
        tree_file = os.path.join(BASE, "logs", "scenario02-tree-loading-fast.txt")
        with io.open(tree_file, "w", encoding="utf-8") as handle:
            handle.write("detected_utc=%s\n" % now())
            handle.write("\n".join(walk(WINDOW, max_depth=22, limit=3200)) + "\n")
        png = screenshot(WINDOW, "02-loading.png")
        attempts.append(
            {
                "attempt": attempt + 1,
                "detected": True,
                "detect_latency_ms": detected_ms,
                "text": found.Name,
                "tree_file": tree_file,
                "screenshot": png,
            }
        )
        break
    attempts.append({"attempt": attempt + 1, "detected": False, "detect_latency_ms": detected_ms})

passed = any(item["detected"] for item in attempts)
observe("scenario02 loading fast retry", [json.dumps(item, ensure_ascii=False) for item in attempts])
with io.open(os.path.join(BASE, "logs", "scenario02-loading-retry.json"), "w", encoding="utf-8") as handle:
    json.dump({"pass": passed, "attempts": attempts}, handle, ensure_ascii=False, indent=2)
print("loading_detected=%s attempts=%d" % (passed, len(attempts)))
