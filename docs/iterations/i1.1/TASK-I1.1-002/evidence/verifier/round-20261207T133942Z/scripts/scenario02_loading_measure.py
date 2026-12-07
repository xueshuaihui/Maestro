"""Measure the real `Loading…` residency of Show Loading with a real mouse click.

UIA `.Click()` on a WebView2 button can block long enough to swallow a 400 ms
state, so the click is sent as a real mouse event (SetCursorPos + mouse_event)
and the live status container is polled at ~5 ms immediately afterwards.
"""

import ctypes
import json
import time

import uiautomation as uia

from uia_common import collect, now, observe, screenshot, write_json

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000), "Tauri window not found"
LOADING_TEXT = "Loading…"


def find_button(name):
    items = collect(WINDOW, lambda c, n=name: c.ControlType == 50000 and c.Name == n)
    assert items, "button not found: %s" % name
    return items[0]


def click_via_mouse(control):
    rect = control.BoundingRectangle
    x = int((rect.left + rect.right) / 2)
    y = int((rect.top + rect.bottom) / 2)
    user32 = ctypes.windll.user32
    user32.SetCursorPos(x, y)
    time.sleep(0.05)
    user32.mouse_event(0x0002, 0, 0, 0, 0)  # LEFTDOWN
    time.sleep(0.03)
    user32.mouse_event(0x0004, 0, 0, 0, 0)  # LEFTUP
    return x, y


def container():
    node = uia.Control(searchFromControl=WINDOW, ClassName="maestro-status", searchDepth=24)
    return node if node.Exists(2, 0.05) else None


def has_in(node, text, depth=6):
    if node is None:
        return False
    try:
        return uia.Control(searchFromControl=node, Name=text, searchDepth=depth).Exists(0, 0)
    except Exception:
        return False


# Make sure the panel is in Ready first.
if not has_in(container(), "Ready"):
    find_button("Invoke system.getStatus").Click()
    time.sleep(1.2)
time.sleep(0.3)
assert has_in(container(), "Ready"), "panel is not Ready before the measurement"

entries = []
for attempt in range(3):
    button = find_button("Show Loading")
    sent = time.perf_counter()
    x, y = click_via_mouse(button)
    sent_done = time.perf_counter()
    first = last = None
    ready = None
    skeleton = []
    shot = None
    shot_ms = None
    polls = 0
    node = container()
    deadline = time.monotonic() + 4.0
    while time.monotonic() < deadline:
        polls += 1
        if node is None or not node.Exists(0, 0):
            node = container()
        if has_in(node, LOADING_TEXT):
            stamp = time.perf_counter()
            if first is None:
                first = stamp
                skeleton = [child.ClassName for child in node.GetChildren()]
                if attempt == 0:  # screenshot only on the first attempt so it cannot skew timing
                    shot_started = time.perf_counter()
                    shot = screenshot(WINDOW, "02-loading.png")
                    shot_ms = round((time.perf_counter() - shot_started) * 1000, 1)
            last = time.perf_counter()
        elif first is not None:
            break
        if has_in(node, "Ready"):
            ready = time.perf_counter()
            break
        time.sleep(0.004)
    if ready is None:
        deadline = time.monotonic() + 5.0
        while time.monotonic() < deadline and not has_in(container(), "Ready"):
            time.sleep(0.02)
        ready = time.perf_counter()
    entries.append(
        {
            "attempt": attempt + 1,
            "click_sent_utc": now(),
            "click_coordinates": [x, y],
            "click_call_ms": round((sent_done - sent) * 1000, 1),
            "polls": polls,
            "loading_first_seen_offset_ms": None if first is None else round((first - sent) * 1000, 1),
            "loading_visible_ms": None if first is None else round((last - first) * 1000, 1),
            "loading_to_ready_ms": None if first is None else round((ready - first) * 1000, 1),
            "skeleton_child_classes": skeleton,
            "skeleton_observed": any("skeleton" in klass for klass in skeleton),
            "screenshot": shot,
            "screenshot_duration_ms": shot_ms,
        }
    )
    time.sleep(0.6)

payload = {
    "observed_at_utc": now(),
    "method": "real mouse click (SetCursorPos + mouse_event) on Show Loading; status container polled every ~5 ms",
    "declared_min_loading_ms": 400,
    "attempts": entries,
    "loading_observed_any_attempt": any(entry["loading_visible_ms"] is not None for entry in entries),
    "max_visible_ms": max(
        [entry["loading_visible_ms"] for entry in entries if entry["loading_visible_ms"] is not None],
        default=None,
    ),
}
write_json("scenario02-loading-measurement.json", payload)
observe("scenario02 loading measurement", [json.dumps(payload, ensure_ascii=False)])
print(json.dumps(entries, ensure_ascii=False, indent=1))
