"""UIA reader for the TASK-I1.1-016 Diagnostics page (DB + Failure Injection).

Primary job of this module is *geometry*: find the real controls (buttons,
checkboxes, radios) rendered inside the Tauri window and return their screen
rectangles so the driver can click them with real hardware input. Exact text is
read through the WebView2 renderer (CDP) in vlib.py; UIA text is kept as raw
evidence.

Usage: python dbread.py <out.json>
"""
import ctypes
import ctypes.wintypes as wt
import json
import sys
import time

import uiautomation as auto

from winctrl import get_window, hwnd, CLASS, TITLE

TEXT_TYPES = {
    "TextControl",
    "ButtonControl",
    "MenuItemControl",
    "HyperlinkControl",
    "EditControl",
    "CheckBoxControl",
    "RadioButtonControl",
    "ComboBoxControl",
    "TabItemControl",
    "ListItemControl",
    "TreeItemControl",
    "ToolTipControl",
}

CONTROL_TYPES = {"ButtonControl", "CheckBoxControl", "RadioButtonControl"}

user32 = ctypes.windll.user32


def rect_of(ctrl):
    r = ctrl.BoundingRectangle
    return [int(r.left), int(r.top), int(r.right), int(r.bottom)]


def flatten(ctrl, depth=0, out=None, max_depth=60):
    if out is None:
        out = []
    if depth > max_depth:
        return out
    try:
        node = {
            "type": ctrl.ControlTypeName,
            "name": (ctrl.Name or "").strip(),
            "rect": rect_of(ctrl),
            "depth": depth,
        }
    except Exception:
        return out
    out.append(node)
    try:
        children = ctrl.GetChildren()
    except Exception:
        children = []
    for child in children:
        flatten(child, depth + 1, out, max_depth)
    return out


def find_group(root, name, max_depth=40):
    stack = [(root, 0)]
    while stack:
        ctrl, depth = stack.pop()
        if depth > max_depth:
            continue
        try:
            if ctrl.ControlTypeName == "GroupControl" and (ctrl.Name or "").strip() == name:
                return ctrl
        except Exception:
            pass
        try:
            children = ctrl.GetChildren()
        except Exception:
            children = []
        for child in reversed(children):
            stack.append((child, depth + 1))
    return None


def toggle_state(ctrl):
    try:
        return int(ctrl.GetTogglePattern().ToggleState)
    except Exception:
        pass
    try:
        return int(ctrl.GetSelectionItemPattern().IsSelected)
    except Exception:
        return None


def collect_controls(root):
    """Every actionable control in the window, with its screen rect."""
    out = []
    nodes = flatten(root)
    stack = [(root, 0)]
    while stack:
        ctrl, depth = stack.pop()
        if depth > 50:
            continue
        try:
            t = ctrl.ControlTypeName
            if t in CONTROL_TYPES:
                out.append({
                    "type": t,
                    "name": (ctrl.Name or "").strip(),
                    "rect": rect_of(ctrl),
                    "toggle": toggle_state(ctrl),
                    "enabled": bool(getattr(ctrl, "IsEnabled", True)),
                })
        except Exception:
            pass
        try:
            children = ctrl.GetChildren()
        except Exception:
            children = []
        for child in reversed(children):
            stack.append((child, depth + 1))
    return nodes, out


SECTIONS = [
    "State Matrix",
    "Daemon Health",
    "Database (diagnostics)",
    "Failure Injection (diagnostics only)",
    "Build & Runtime",
]


def read():
    h = hwnd()
    if not h:
        return {"ok": False, "error": "window_not_found"}
    root = auto.ControlFromHandle(h)
    if root is None:
        return {"ok": False, "error": "uia_root_unavailable", "hwnd": int(h)}
    nodes, controls = collect_controls(root)
    sections = {}
    for name in SECTIONS:
        g = find_group(root, name)
        if g is None:
            sections[name] = {"found": False}
            continue
        snodes = flatten(g)
        sections[name] = {
            "found": True,
            "rect": rect_of(g),
            "nodes": snodes,
            "texts": [n["name"] for n in snodes if n["type"] == "TextControl" and n["name"]],
            "buttons": [c for c in controls
                        if c["type"] == "ButtonControl" and c["name"]
                        and point_in(c["rect"], rect_of(g))],
        }
    # focus/scroll viewport
    client = wt.RECT()
    user32.GetClientRect(h, ctypes.byref(client))
    origin = wt.POINT(0, 0)
    user32.ClientToScreen(h, ctypes.byref(origin))
    return {
        "ok": True,
        "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "hwnd": int(h),
        "window_title": root.Name or "",
        "window_rect": rect_of(root),
        "client_rect_screen": [origin.x, origin.y,
                               origin.x + client.right, origin.y + client.bottom],
        "uia_node_count": len(nodes),
        "controls": controls,
        "sections": sections,
        "nodes": nodes,
    }


def point_in(inner, outer):
    cx = (inner[0] + inner[2]) // 2
    cy = (inner[1] + inner[3]) // 2
    return outer[0] <= cx <= outer[2] and outer[1] <= cy <= outer[3]


def find_control(name, types=None, nth=0):
    data = read()
    if not data.get("ok"):
        return None, data
    matches = [c for c in data["controls"]
               if c["name"] == name and (types is None or c["type"] in types)]
    if nth >= len(matches):
        return None, data
    return matches[nth], data


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "uia-db.json"
    data = read()
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(data, fh, ensure_ascii=False, indent=1)
    summary = {
        "ok": data.get("ok"),
        "out": out,
        "uia_node_count": data.get("uia_node_count"),
        "sections": {k: v.get("found") for k, v in (data.get("sections") or {}).items()},
        "controls": [
            {"type": c["type"], "name": c["name"], "rect": c["rect"],
             "toggle": c["toggle"], "enabled": c["enabled"]}
            for c in (data.get("controls") or [])
            if c["name"] in (
                "Refresh DB Status", "Create / Migrate", "Backup Now", "Restore…",
                "Inject Failing Migration", "Run Injected Migrate",
                "Refresh Injection Status", "Reuse last key (replay)",
                "Cancel", "Confirm Restore",
                "I understand this replaces the current database",
            ) or c["type"] == "RadioButtonControl"
        ],
    }
    print(json.dumps(summary, ensure_ascii=False))
    return 0 if data.get("ok") else 3


if __name__ == "__main__":
    sys.exit(main())
