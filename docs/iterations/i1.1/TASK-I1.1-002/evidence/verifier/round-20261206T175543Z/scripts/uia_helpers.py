import datetime
import hashlib
import io
import json
import os
import time

import uiautomation as uia

BASE = r"C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier\round-20261206T175543Z"
RAW_PNG = r"C:\Users\xuesh\.maestro\tmp\verifier-round-20261206T175543Z\raw_png"
OBS = os.path.join(BASE, "logs", "uia-observations.txt")


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="milliseconds")


def observe(label, lines):
    os.makedirs(os.path.dirname(OBS), exist_ok=True)
    with io.open(OBS, "a", encoding="utf-8") as handle:
        handle.write("=== %s %s ===\n" % (now(), label))
        for line in lines:
            handle.write(str(line) + "\n")
        handle.write("\n")


def walk(control, depth=0, max_depth=12, limit=400):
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
    except Exception as exc:  # UIA trees can race with renderer updates
        out.append("  " * depth + "WALK_ERROR %s" % exc)
    return out


def find_window(timeout=20.0, name="Maestro Desktop Client"):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        for child in uia.GetRootControl().GetChildren():
            if child.Name == name and child.ControlType in (50032, 50033):
                return child
        time.sleep(0.2)
    return None


def screenshot(control, name):
    os.makedirs(RAW_PNG, exist_ok=True)
    path = os.path.join(RAW_PNG, name)
    bmp = uia.Bitmap.FromControl(control)
    bmp.ToFile(path)
    digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
    observe("screenshot %s" % name, ["path=%s" % path, "bytes=%d" % os.path.getsize(path), "sha256=%s" % digest])
    return path


def find_by_name(control, name, exact=True):
    condition = uia.PropertyCondition(uia.AutomationElement.NameProperty, name)
    found = control.FindFirst(uia.TreeScope.Descendants, condition)
    if found is not None and found.Exists(0, 0):
        return found
    for item in walk(control, max_depth=14):
        if ("name=%r" % name) in item:
            pass
    return None


def all_text(control, max_depth=18):
    values = []
    for line in walk(control, max_depth=max_depth, limit=1200):
        marker = "name="
        if marker in line:
            start = line.index(marker) + len(marker)
            value = line[start:].split(" class=", 1)[0]
            if value not in ("''", ""):
                values.append(value)
    return values
