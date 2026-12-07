"""Shared UIA helpers for G-CLIENT round-20261207T133942Z.

Evidence rules for this round:
  * judgement only from real UIA control tree / real process data;
  * screenshots only via uiautomation.Bitmap.FromControl(...).ToFile(...);
  * PNGs are written straight into <round>/screenshots/ (GDI channel).
"""

import datetime
import hashlib
import io
import json
import os
import time

import uiautomation as uia

BASE = r"C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261207T133942Z"
LOG_DIR = os.path.join(BASE, "logs")
SHOT_DIR = os.path.join(BASE, "screenshots")
OBS = os.path.join(LOG_DIR, "uia-observations.txt")

WINDOW_NAME = "Maestro Desktop Client"


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="milliseconds")


def observe(label, lines):
    os.makedirs(LOG_DIR, exist_ok=True)
    with io.open(OBS, "a", encoding="utf-8") as handle:
        handle.write("=== %s %s ===\n" % (now(), label))
        for line in lines:
            handle.write(str(line) + "\n")
        handle.write("\n")


def walk(control, depth=0, max_depth=14, limit=600):
    out = []
    if control is None or depth > max_depth or len(out) >= limit:
        return out
    try:
        out.append(
            "  " * depth
            + "type=%s name=%r class=%r id=%r rect=%s pid=%s"
            % (
                control.ControlType,
                control.Name,
                control.ClassName,
                control.AutomationId,
                control.BoundingRectangle,
                control.ProcessId,
            )
        )
        for child in control.GetChildren():
            out.extend(walk(child, depth + 1, max_depth, limit - len(out)))
    except Exception as exc:  # UIA trees race with the renderer
        out.append("  " * depth + "WALK_ERROR %s" % exc)
    return out


def find_window(timeout=45.0):
    """Real app window on the interactive desktop (excludes search UI chrome)."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            for child in uia.GetRootControl().GetChildren():
                if (
                    child.Name == WINDOW_NAME
                    and child.ControlType in (50032, 50033)
                    and child.ClassName != "CASCADIA_HOSTING_WINDOW_CLASS"
                ):
                    return child
        except Exception:
            pass
        time.sleep(0.2)
    return None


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


def by_name(root, name, control_type=None):
    def match(control):
        if control.Name != name:
            return False
        return control_type is None or control.ControlType == control_type

    items = collect(root, match)
    return items[0] if items else None


def text_count(control):
    values = []
    for line in walk(control, max_depth=20, limit=4000):
        if "name=" in line:
            start = line.index("name=") + len("name=")
            value = line[start:].split(" class=", 1)[0]
            if value not in ("''", ""):
                values.append(value)
    return len(values)


def click_mouse(control):
    """Real mouse click on the control centre (SetCursorPos + mouse_event).

    UIA `.Click()` on WebView2 content can block long enough to swallow a short
    render state, so state buttons are clicked with real mouse input.
    """
    import ctypes

    rect = control.BoundingRectangle
    x = int((rect.left + rect.right) / 2)
    y = int((rect.top + rect.bottom) / 2)
    user32 = ctypes.windll.user32
    user32.SetCursorPos(x, y)
    time.sleep(0.05)
    user32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.03)
    user32.mouse_event(0x0004, 0, 0, 0, 0)
    return x, y


def screenshot(control, name):
    """Only allowed capture channel: UIA Bitmap (GDI) of the real control."""
    os.makedirs(SHOT_DIR, exist_ok=True)
    path = os.path.join(SHOT_DIR, name)
    bitmap = uia.Bitmap.FromControl(control)
    bitmap.ToFile(path)
    digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
    observe(
        "screenshot %s" % name,
        [
            "path=%s" % path,
            "bytes=%d" % os.path.getsize(path),
            "sha256=%s" % digest,
            "channel=uiautomation.Bitmap.FromControl(control).ToFile(path)",
        ],
    )
    return {"path": path, "bytes": os.path.getsize(path), "sha256": digest}


def save_tree(control, filename, max_depth=22, limit=3600):
    lines = walk(control, max_depth=max_depth, limit=limit)
    path = os.path.join(LOG_DIR, filename)
    with io.open(path, "w", encoding="utf-8") as handle:
        handle.write("captured_utc=%s\n" % now())
        handle.write("\n".join(lines) + "\n")
    return path


def tree_text(control, max_depth=22, limit=3600):
    return "\n".join(walk(control, max_depth=max_depth, limit=limit))


def write_json(filename, payload):
    path = os.path.join(LOG_DIR, filename)
    with io.open(path, "w", encoding="utf-8") as handle:
        json.dump(payload, handle, ensure_ascii=False, indent=2)
    return path
