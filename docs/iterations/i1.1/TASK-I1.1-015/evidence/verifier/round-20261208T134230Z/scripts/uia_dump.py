"""UIA tree dump for Maestro Desktop Client (verifier evidence helper)."""
import json
import sys
import time

import uiautomation as auto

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


def walk(ctrl, depth, out, max_depth=40):
    if depth > max_depth:
        return
    try:
        name = ctrl.Name or ""
        ctype = ctrl.ControlTypeName
        aid = ctrl.AutomationId or ""
        cls = ctrl.ClassName or ""
        crect = ctrl.BoundingRectangle
        rect = [crect.left, crect.top, crect.right, crect.bottom]
    except Exception:
        return
    out.append(
        {
            "depth": depth,
            "type": ctype,
            "name": name,
            "automation_id": aid,
            "class": cls,
            "rect": rect,
            "focused": bool(getattr(ctrl, "HasKeyboardFocus", False)),
        }
    )
    try:
        children = ctrl.GetChildren()
    except Exception:
        children = []
    for c in children:
        walk(c, depth + 1, out)


def main():
    title = sys.argv[1] if len(sys.argv) > 1 else "Maestro Desktop Client"
    outfile = sys.argv[2] if len(sys.argv) > 2 else "uia-tree.json"
    win = auto.WindowControl(searchDepth=1, Name=title)
    if not win.Exists(3, 3):
        print(json.dumps({"error": "window not found", "title": title}))
        return 1
    nodes = []
    walk(win, 0, nodes)
    text_items = [n for n in nodes if n["type"] in TEXT_TYPES and n["name"].strip()]
    payload = {
        "window_title": win.Name,
        "window_handle": win.NativeWindowHandle,
        "window_rect": [
            win.BoundingRectangle.left,
            win.BoundingRectangle.top,
            win.BoundingRectangle.right,
            win.BoundingRectangle.bottom,
        ],
        "total_nodes": len(nodes),
        "uia_text_item_count": len(text_items),
        "dumped_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "nodes": nodes,
    }
    with open(outfile, "w", encoding="utf-8") as f:
        json.dump(payload, f, ensure_ascii=False, indent=1)
    print(
        json.dumps(
            {
                "window_title": payload["window_title"],
                "total_nodes": len(nodes),
                "uia_text_item_count": len(text_items),
                "outfile": outfile,
            }
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
