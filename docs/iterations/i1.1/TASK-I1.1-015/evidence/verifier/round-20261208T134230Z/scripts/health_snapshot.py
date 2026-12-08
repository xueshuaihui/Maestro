"""Read Daemon Health fields from the REAL Maestro Desktop Client via UIA.

Usage: python health_snapshot.py [output.json]
Prints a compact JSON summary and writes the full UIA-derived snapshot.
"""
import json
import sys
import time

import uiautomation as auto

TITLE = "Maestro Desktop Client"
TEXT_TYPES = {
    "TextControl", "ButtonControl", "MenuItemControl", "HyperlinkControl",
    "EditControl", "CheckBoxControl", "RadioButtonControl", "ComboBoxControl",
    "TabItemControl", "ListItemControl", "TreeItemControl", "ToolTipControl",
}
LABELS = [
    "Instance ID", "PID", "Parent PID", "State", "Reason", "Heartbeat Seq",
    "Heartbeat At", "Started At", "Uptime (ms)", "Uptime", "Correlation ID",
    "Shutdown Result", "Shutdown Message", "Shutdown Correlation ID",
    "App", "Version", "Build Channel", "Commit", "Build ID", "Contract Version",
    "Data Source", "Mock Mode", "Product Version", "Version Contract",
]


def walk(ctrl, depth, nodes, max_depth=40):
    if depth > max_depth:
        return
    try:
        name = ctrl.Name or ""
        ctype = ctrl.ControlTypeName
        rect = ctrl.BoundingRectangle
        node = {
            "depth": depth,
            "type": ctype,
            "name": name,
            "automation_id": ctrl.AutomationId or "",
            "class": ctrl.ClassName or "",
            "rect": [rect.left, rect.top, rect.right, rect.bottom],
            "enabled": bool(getattr(ctrl, "IsEnabled", True)),
            "offscreen": bool(getattr(ctrl, "IsOffscreen", False)),
        }
    except Exception:
        return
    nodes.append(node)
    try:
        children = ctrl.GetChildren()
    except Exception:
        children = []
    for child in children:
        walk(child, depth + 1, nodes, max_depth)


def snapshot():
    win = auto.WindowControl(searchDepth=1, Name=TITLE)
    if not win.Exists(3, 3):
        raise SystemExit("window not found")
    nodes = []
    walk(win, 0, nodes)
    names = [n["name"] for n in nodes if n["type"] in TEXT_TYPES and n["name"].strip()]
    fields = {}
    # Each field is a ListItemControl whose accessible name is the label;
    # the value is the first distinct text node inside that list item.
    for label in LABELS:
        for i, node in enumerate(nodes):
            if node["type"] == "ListItemControl" and node["name"].strip() == label:
                for following in nodes[i + 1:]:
                    if following["type"] == "ListItemControl":
                        break
                    if (following["type"] in TEXT_TYPES
                            and following["name"].strip()
                            and following["name"].strip() != label):
                        fields[label] = following["name"].strip()
                        break
                break
    # Health banner is a StatusBarControl inside the Daemon Health group.
    banner = []
    for i, node in enumerate(nodes):
        if node["type"] == "StatusBarControl":
            parts = []
            for following in nodes[i + 1:]:
                if following["type"] == "ListControl":
                    break
                if following["type"] in TEXT_TYPES and following["name"].strip():
                    parts.append(following["name"].strip())
            text = "".join(parts)
            if any(s in text for s in ("RUNNING", "DISCONNECTED", "STOPPED")):
                banner.append(text)
    return {
        "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "captured_at_epoch_ms": int(time.time() * 1000),
        "window_title": win.Name,
        "window_handle": win.NativeWindowHandle,
        "window_rect": [win.BoundingRectangle.left, win.BoundingRectangle.top,
                        win.BoundingRectangle.right, win.BoundingRectangle.bottom],
        "uia_text_item_count": len(names),
        "total_nodes": len(nodes),
        "named_text_nodes": names,
        "health_banner": banner,
        "fields": fields,
        "nodes": nodes,
    }


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "health-snapshot.json"
    data = snapshot()
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(data, fh, ensure_ascii=False, indent=1)
    print(json.dumps({
        "out": out,
        "captured_at_utc": data["captured_at_utc"],
        "uia_text_item_count": data["uia_text_item_count"],
        "health_banner": data["health_banner"],
        "fields": data["fields"],
    }, ensure_ascii=False))


if __name__ == "__main__":
    main()
