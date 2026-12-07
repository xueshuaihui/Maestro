"""Scroll the design-system page until the Accessibility block is on screen, then
capture StatusTag colour + grayscale crops and dump the form-error association nodes
(deep walk, so the error text node and its field parent are included)."""
import json
import time

import uiautomation as auto

import shotpy

TITLE = "Maestro Desktop Client"
SHOTS = "../screenshots"
OUT = {}


def find_by_name(ctrl, name, ctype=None, max_depth=40):
    stack = [(ctrl, 0)]
    while stack:
        c, d = stack.pop(0)
        if d > max_depth:
            continue
        try:
            if (c.Name or "") == name and (ctype is None or c.ControlTypeName == ctype):
                return c
        except Exception:  # noqa: BLE001
            pass
        try:
            stack.extend((k, d + 1) for k in c.GetChildren())
        except Exception:  # noqa: BLE001
            pass
    return None


def nodes_of(ctrl, depth, acc, max_depth=6):
    if depth > max_depth:
        return
    try:
        r = ctrl.BoundingRectangle
        acc.append({
            "depth": depth,
            "type": ctrl.ControlTypeName,
            "name": (ctrl.Name or "")[:200],
            "class": (ctrl.ClassName or "")[:140],
            "aid": ctrl.AutomationId or "",
            "helptext": (getattr(ctrl, "HelpText", "") or "")[:200],
            "isenabled": bool(getattr(ctrl, "IsEnabled", True)),
            "rect": [r.left, r.top, r.right, r.bottom],
        })
    except Exception:  # noqa: BLE001
        return
    try:
        kids = ctrl.GetChildren()
    except Exception:  # noqa: BLE001
        kids = []
    for k in kids:
        nodes_of(k, depth + 1, acc, max_depth)


def main():
    w = auto.WindowControl(searchDepth=1, Name=TITLE)
    if not w.Exists(3, 3):
        raise SystemExit("window not found")
    wr = w.BoundingRectangle
    OUT["window_rect"] = [wr.left, wr.top, wr.right, wr.bottom]
    auto.SetCursorPos((wr.left + wr.right) // 2, (wr.top + wr.bottom) // 2)
    time.sleep(0.3)

    target = None
    for attempt in range(14):
        target = find_by_name(w, "Status without colour")
        if target is not None:
            r = target.BoundingRectangle
            if wr.top + 40 < r.top and r.bottom < wr.bottom - 20:
                OUT["scroll_steps"] = attempt
                break
        auto.WheelDown(waitTime=0.12)
        time.sleep(0.4)
    if target is None:
        OUT["error"] = "Status without colour group not found"
        print(json.dumps(OUT))
        return

    r = target.BoundingRectangle
    OUT["group_rect"] = [r.left, r.top, r.right, r.bottom]
    shotpy.capture_window(TITLE, f"{SHOTS}/A10-accessibility-section.png")
    shotpy.capture_crop_zoom(r.left - 8, r.top - 8, (r.right - r.left) + 16,
                             (r.bottom - r.top) + 16, f"{SHOTS}/A11-statustags-colour.png", scale=3)
    shotpy.capture_crop_zoom_gray(r.left - 8, r.top - 8, (r.right - r.left) + 16,
                                  (r.bottom - r.top) + 16,
                                  f"{SHOTS}/A12-statustags-grayscale.png", scale=3)

    tags = []
    for kid in target.GetChildren():
        for t in kid.GetChildren():
            tags.append({
                "type": t.ControlTypeName,
                "name": (t.Name or "")[:160],
                "class": (t.ClassName or "")[:120],
                "helptext": (getattr(t, "HelpText", "") or "")[:120],
            })
    OUT["tags"] = tags

    field = find_by_name(w, "Session name")
    if field is not None:
        acc = []
        parent = field.GetParentControl()
        nodes_of(parent, 0, acc, max_depth=5)
        OUT["form_error_card_nodes"] = acc
        r2 = parent.BoundingRectangle
        shotpy.capture_crop_zoom(r2.left - 6, r2.top - 6, (r2.right - r2.left) + 12,
                                 (r2.bottom - r2.top) + 12,
                                 f"{SHOTS}/A13-form-error-card.png", scale=3)
    else:
        OUT["form_error_card_nodes"] = {"error": "field not found"}

    with open("a11y_detail.json", "w", encoding="utf-8") as f:
        json.dump(OUT, f, ensure_ascii=False, indent=1)
    print(json.dumps(OUT, ensure_ascii=False)[:1500])


if __name__ == "__main__":
    main()
