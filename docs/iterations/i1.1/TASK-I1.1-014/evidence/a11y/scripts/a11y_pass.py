"""A11Y pass on the installed Maestro Desktop Client (design system page).

All navigation uses real injected keyboard input (uiautomation.SendKeys -> keybd_event).
Produces: tab order (12 steps) + focus-ring measurement, modal focus capture/return via
Esc, form-error focus A/B diff, StatusTag UIA attributes + grayscale capture.
"""
import json
import re
import sys
import time

import uiautomation as auto

import shotpy
from tabscan12 import ring_stats

TITLE = "Maestro Desktop Client"
SHOTS = "../screenshots"
OUT = {}


def win():
    w = auto.WindowControl(searchDepth=1, Name=TITLE)
    if not w.Exists(3, 3):
        raise SystemExit("window not found")
    return w


def finfo():
    f = auto.GetFocusedControl()
    if f is None:
        return {"type": "none", "name": ""}
    try:
        r = f.BoundingRectangle
        return {
            "type": f.ControlTypeName,
            "name": (f.Name or "")[:90],
            "class": (f.ClassName or "")[:130],
            "aid": f.AutomationId or "",
            "rect": [r.left, r.top, r.right, r.bottom],
        }
    except Exception as exc:  # noqa: BLE001
        return {"type": "error", "error": str(exc)}


def tab_until(pattern, max_steps=60, label=""):
    rx = re.compile(pattern)
    seen = []
    for i in range(max_steps):
        auto.SendKeys("{Tab}", waitTime=0.06)
        time.sleep(0.32)
        info = finfo()
        seen.append(info.get("name", ""))
        if rx.search(info.get("name", "") or ""):
            return info, i + 1, seen
    return None, max_steps, seen


def walk(ctrl, depth, acc, max_depth=14):
    if depth > max_depth:
        return
    try:
        r = ctrl.BoundingRectangle
        acc.append({
            "depth": depth,
            "type": ctrl.ControlTypeName,
            "name": (ctrl.Name or "")[:160],
            "class": (ctrl.ClassName or "")[:120],
            "aid": ctrl.AutomationId or "",
            "helptext": (getattr(ctrl, "HelpText", "") or "")[:160],
            "rect": [r.left, r.top, r.right, r.bottom],
        })
    except Exception:  # noqa: BLE001
        return
    try:
        kids = ctrl.GetChildren()
    except Exception:  # noqa: BLE001
        kids = []
    for k in kids:
        walk(k, depth + 1, acc, max_depth)


def find_by_name(ctrl, name, ctype=None, max_depth=30):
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


def crop_diff(r, a_path, b_path, pad=6):
    x0, y0, x1, y1 = r
    w = (x1 - x0) + 2 * pad
    h = (y1 - y0) + 2 * pad
    shotpy.capture_crop_zoom(x0 - pad, y0 - pad, w, h, a_path, scale=4)
    return w, h


def pixel_diff(r, pad=4):
    x0, y0, x1, y1 = r
    wa = (x1 - x0) + 2 * pad
    hb = (y1 - y0) + 2 * pad
    raw1, w, h = shotpy.capture(x0 - pad, y0 - pad, wa, hb)
    return raw1, w, h


def compare(raw1, raw2, w, h):
    stride = w * 3 + 1
    diff = 0
    maxdev = 0
    total = w * h
    for row in range(h):
        base = row * stride + 1
        for col in range(w):
            i = base + col * 3
            d = max(abs(raw1[i] - raw2[i]), abs(raw1[i + 1] - raw2[i + 1]),
                    abs(raw1[i + 2] - raw2[i + 2]))
            if d > 8:
                diff += 1
            if d > maxdev:
                maxdev = d
    return {"diff_px": diff, "total_px": total, "ratio": round(diff / total, 4),
            "max_channel_delta": maxdev}


def main():
    w = win()
    w.SetFocus()
    time.sleep(0.4)
    auto.SendKeys("{Ctrl}{Home}", waitTime=0.2)
    time.sleep(0.3)

    # ---- 1. tab order, 12 steps from the page top -------------------------------
    steps = []
    for i in range(12):
        auto.SendKeys("{Tab}", waitTime=0.08)
        time.sleep(0.35)
        info = finfo()
        rect = info.get("rect") or []
        shotpy.capture_window(TITLE, f"{SHOTS}/A03-tab-{i + 1:02d}.png")
        if len(rect) == 4 and rect[2] > rect[0]:
            shotpy.capture_crop_zoom(rect[0] - 8, rect[1] - 8,
                                     (rect[2] - rect[0]) + 16, (rect[3] - rect[1]) + 16,
                                     f"{SHOTS}/A03-tab-{i + 1:02d}-zoom.png", scale=4)
        info["step"] = i + 1
        info["ring"] = ring_stats(rect) if len(rect) == 4 else {}
        steps.append(info)
    OUT["tab_order_12"] = steps

    # ---- 2. modal focus capture, internal cycle, Esc return ---------------------
    got, n, seen = tab_until(r"^Open Modal$", 40)
    OUT["tab_to_open_modal"] = {"reached": bool(got), "steps": n, "trail": seen}
    if got:
        auto.SendKeys("{Enter}", waitTime=0.2)
        time.sleep(0.9)
        shotpy.capture_window(TITLE, f"{SHOTS}/A04-modal-open.png")
        inside = []
        for k in range(3):
            inside.append(finfo())
            shotpy.capture_window(TITLE, f"{SHOTS}/A04-modal-inner-{k + 1:02d}.png")
            auto.SendKeys("{Tab}", waitTime=0.08)
            time.sleep(0.35)
        OUT["modal_focus_inside"] = inside
        auto.SendKeys("{Esc}", waitTime=0.2)
        time.sleep(0.9)
        back = finfo()
        shotpy.capture_window(TITLE, f"{SHOTS}/A05-modal-esc-return.png")
        OUT["modal_esc_focus_return"] = back

    # ---- 3. form error field: readable text + focus A/B -------------------------
    got, n, seen = tab_until(r"^Session name$", 60)
    OUT["tab_to_session_name"] = {"reached": bool(got), "steps": n}
    if got:
        rect = tuple(got["rect"])
        raw_focus, ww, hh = pixel_diff(rect)
        shotpy.capture_crop_zoom(rect[0] - 6, rect[1] - 6,
                                 (rect[2] - rect[0]) + 12, (rect[3] - rect[1]) + 12,
                                 f"{SHOTS}/A06-form-error-focused.png", scale=4)
        auto.SendKeys("{Tab}", waitTime=0.1)
        time.sleep(0.5)
        raw_blur, _, _ = pixel_diff(rect)
        shotpy.capture_crop_zoom(rect[0] - 6, rect[1] - 6,
                                 (rect[2] - rect[0]) + 12, (rect[3] - rect[1]) + 12,
                                 f"{SHOTS}/A06-form-error-unfocused.png", scale=4)
        OUT["form_error_focus_ab"] = {"rect": list(rect), **compare(raw_focus, raw_blur, ww, hh)}
        # error text node + its relation to the field
        acc = []
        walk(w, 0, acc)
        err = [a for a in acc if "Session name is required" in (a["name"] or "")]
        field = [a for a in acc if a["type"] == "EditControl" and a["name"] == "Session name"]
        OUT["form_error_text_nodes"] = err
        OUT["form_error_field"] = field
        shotpy.capture_window(TITLE, f"{SHOTS}/A07-form-error-section.png")

    # ---- 4. StatusTag group: UIA attributes + grayscale -------------------------
    group = find_by_name(w, "Status without colour")
    if group is not None:
        acc = []
        walk(group, 0, acc)
        OUT["statustag_group"] = acc
        r = group.BoundingRectangle
        shotpy.capture_crop_zoom(r.left - 6, r.top - 6, (r.right - r.left) + 12,
                                 (r.bottom - r.top) + 12, f"{SHOTS}/A08-statustags.png", scale=3)
        shotpy.capture_crop_zoom_gray(r.left - 6, r.top - 6, (r.right - r.left) + 12,
                                     (r.bottom - r.top) + 12,
                                     f"{SHOTS}/A09-statustags-grayscale.png", scale=3)
        shotpy.capture_window(TITLE, f"{SHOTS}/A08-statustags-window.png")
    else:
        OUT["statustag_group"] = {"error": "group not found in UIA tree"}

    with open("a11y_pass.json", "w", encoding="utf-8") as f:
        json.dump(OUT, f, ensure_ascii=False, indent=1)
    print(json.dumps({k: (v if k not in ("tab_order_12", "statustag_group") else len(v))
                      for k, v in OUT.items()}, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
