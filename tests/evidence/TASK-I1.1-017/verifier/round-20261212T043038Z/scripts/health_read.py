"""Read the Daemon Health block of the REAL Maestro Desktop Client via UIA.

Structured, repeatable reader used as the primary observation channel for the
three frozen client scenarios. It walks the live UIA tree under the Tauri
window, locates the "Daemon Health" group, and normalises it into:

  banner   : ["RUNNING", "(running)", "-", "reason:", "ok"]
  state    : "RUNNING"
  reason   : "ok"
  fields   : {Instance ID: ..., PID: ..., Heartbeat Seq: ...}
  buttons  : {Refresh Health: [l,t,r,b], ...}

Usage:
  python health_read.py [--out out.json] [--quiet]
Exit code 0 when the block was found, 3 when it was not.
"""

import argparse
import ctypes
import ctypes.wintypes as wt
import json
import re
import sys
import time

import uiautomation as auto

TITLE = "Maestro Desktop Client"
CLASS = "Tauri Window"

TEXT_TYPES = {
    "TextControl",
    "ButtonControl",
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

user32 = ctypes.windll.user32


def hwnd():
    h = user32.FindWindowW(CLASS, TITLE) or user32.FindWindowW(None, TITLE)
    return h or 0


def rect_of(ctrl):
    r = ctrl.BoundingRectangle
    return [int(r.left), int(r.top), int(r.right), int(r.bottom)]


def find_group(root, name, max_depth=30):
    """Depth-first search for a GroupControl whose accessible name matches."""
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


def flatten(ctrl, depth=0, out=None, max_depth=40):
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


def parse_block(nodes):
    """Normalise the Daemon Health subtree into banner/state/reason/fields/buttons.

    The antd description rows render as: ListItemControl(label) + a sibling
    GroupControl holding the value TextControl, so rows are rebuilt geometrically
    (same y band, value to the right of the label) instead of by subtree nesting.
    """
    fields = {}
    buttons = {}
    texts = [n for n in nodes if n["type"] == "TextControl" and n["name"]]
    listitems = [n for n in nodes if n["type"] == "ListItemControl" and n["name"]]

    for node in nodes:
        if node["type"] == "ButtonControl" and node["name"]:
            buttons[node["name"]] = node["rect"]

    def same_row(a, b, tol=6):
        return abs(a[1] - b[1]) <= tol and abs(a[3] - b[3]) <= tol

    first_y = min((n["rect"][1] for n in listitems), default=None)
    banner_nodes = [n for n in texts if first_y is None or n["rect"][3] <= first_y]
    banner_nodes = [n for n in banner_nodes if n["name"] != "Daemon Health"]
    banner_nodes.sort(key=lambda n: n["rect"][0])
    banner_parts = [n["name"] for n in banner_nodes]
    banner = " ".join(banner_parts)

    for label_node in listitems:
        label = label_node["name"]
        value_parts = [
            n["name"]
            for n in texts
            if same_row(n["rect"], label_node["rect"]) and n["rect"][0] >= label_node["rect"][2]
        ]
        if value_parts:
            fields[label] = "".join(value_parts).strip()

    state = None
    for word in ("RUNNING", "DISCONNECTED", "STOPPED", "STARTING", "UNKNOWN"):
        if word in banner_parts or fields.get("State") == word:
            state = word if word in banner_parts else fields.get("State")
            break
    if state is None and fields.get("State"):
        state = fields["State"]

    reason = fields.get("Reason")
    if reason is None:
        m = re.search(r"reason:\s*([A-Za-z0-9_\-]+)", banner)
        if m:
            reason = m.group(1)

    return {
        "banner": banner,
        "banner_parts": banner_parts,
        "state": state,
        "reason": reason,
        "fields": fields,
        "buttons": buttons,
    }


def read(include_nodes=False):
    h = hwnd()
    if not h:
        return {"ok": False, "error": "window_not_found"}
    root = auto.ControlFromHandle(h)
    group = find_group(root, "Daemon Health")
    if group is None:
        return {
            "ok": False,
            "error": "daemon_health_block_not_found",
            "hwnd": int(h),
            "uia_root_name": root.Name or "",
        }
    nodes = flatten(group)
    block = parse_block(nodes)
    result = {
        "ok": True,
        "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "captured_at_epoch_ms": int(time.time() * 1000),
        "hwnd": int(h),
        "window_rect": rect_of(root),
        "block_rect": rect_of(group),
        "uia_node_count_in_block": len(nodes),
        "banner": block["banner"],
        "banner_parts": block["banner_parts"],
        "state": block["state"],
        "reason": block["reason"],
        "fields": block["fields"],
        "buttons": block["buttons"],
    }
    if include_nodes:
        result["nodes"] = nodes
    return result


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=None)
    ap.add_argument("--quiet", action="store_true")
    ap.add_argument("--nodes", action="store_true")
    args = ap.parse_args()

    data = read(include_nodes=args.nodes)
    if args.out:
        with open(args.out, "w", encoding="utf-8") as fh:
            json.dump(data, fh, ensure_ascii=False, indent=1)
    if not args.quiet:
        print(
            json.dumps(
                {
                    "ok": data.get("ok"),
                    "error": data.get("error"),
                    "captured_at_utc": data.get("captured_at_utc"),
                    "captured_at_epoch_ms": data.get("captured_at_epoch_ms"),
                    "banner": data.get("banner"),
                    "state": data.get("state"),
                    "reason": data.get("reason"),
                    "fields": data.get("fields"),
                    "buttons": list((data.get("buttons") or {}).keys()),
                },
                ensure_ascii=False,
            )
        )
    return 0 if data.get("ok") else 3


if __name__ == "__main__":
    sys.exit(main())
