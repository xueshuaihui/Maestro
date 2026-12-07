"""Tab-order + focus-ring evidence for the installed Maestro Desktop Client.

Real key injection via uiautomation.SendKeys (keybd_event). For every Tab step we
record the focused control from UIA, take a window screenshot, a 4x zoom crop of the
focused rect, and measure how much of the ring band around the control is painted in
a saturated "focus ring" colour (bluish), i.e. whether the focus indicator is visible.
"""
import json
import sys
import time

import uiautomation as auto

import shotpy

TITLE = "Maestro Desktop Client"
STEPS = int(sys.argv[1]) if len(sys.argv) > 1 else 12
PREFIX = sys.argv[2] if len(sys.argv) > 2 else "tab"


def focus_info():
    f = auto.GetFocusedControl()
    if f is None:
        return {"type": "none", "name": "", "class": "", "rect": []}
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
        return {"type": "error", "error": str(exc), "rect": []}


def ring_stats(r):
    """Measure the painted focus ring in the 6px band just outside the focused rect.

    The page background is white, so any band pixel that deviates from white by more
    than 8 levels in some channel is painted content (the antd focus outline is a pale
    blue such as #e6f4ff / #bae0ff). We report the non-white pixel count, its share of
    the band, the mean colour of those pixels and how far the strongest pixel is from
    white. A visible ring yields non-white pixels on all four sides.
    """
    x0, y0, x1, y1 = r
    if x1 <= x0 or y1 <= y0:
        return {"band_px": 0, "painted_px": 0, "painted_ratio": 0.0}
    pad = 6
    raw, w, h = shotpy.capture(x0 - pad, y0 - pad, (x1 - x0) + 2 * pad, (y1 - y0) + 2 * pad)
    stride = w * 3 + 1
    band = 0
    painted = 0
    sr = sg = sb = 0
    maxdev = 0
    sides = {"top": 0, "bottom": 0, "left": 0, "right": 0}
    for row in range(h):
        for col in range(w):
            if (pad <= row <= h - pad - 1) and (pad <= col <= w - pad - 1):
                continue
            base = row * stride + 1 + col * 3
            b = raw[base]
            g = raw[base + 1]
            r_ = raw[base + 2]
            band += 1
            dev = max(255 - r_, 255 - g, 255 - b)
            if dev > maxdev:
                maxdev = dev
            if dev > 8:
                painted += 1
                sr += r_
                sg += g
                sb += b
                if row < pad:
                    sides["top"] += 1
                elif row >= h - pad:
                    sides["bottom"] += 1
                if col < pad:
                    sides["left"] += 1
                elif col >= w - pad:
                    sides["right"] += 1
    mean = [round(sr / painted), round(sg / painted), round(sb / painted)] if painted else []
    return {
        "band_px": band,
        "painted_px": painted,
        "painted_ratio": round(painted / band, 4) if band else 0,
        "mean_color_rgb": mean,
        "max_deviation_from_white": maxdev,
        "painted_by_side": sides,
    }


def main():
    win = auto.WindowControl(searchDepth=1, Name=TITLE)
    if not win.Exists(3, 3):
        raise SystemExit("window not found")
    win.SetFocus()
    time.sleep(0.4)
    # park the caret on a non-interactive heading so Tab starts from the page top
    auto.SendKeys("{Ctrl}{Home}", waitTime=0.2)
    time.sleep(0.3)
    steps = []
    for i in range(STEPS):
        auto.SendKeys("{Tab}", waitTime=0.08)
        time.sleep(0.35)
        info = focus_info()
        rect = info.get("rect") or []
        shotpy.capture_window(TITLE, f"{PREFIX}-{i + 1:02d}.png")
        if len(rect) == 4 and rect[2] > rect[0]:
            shotpy.capture_crop_zoom(
                max(0, rect[0] - 8), max(0, rect[1] - 8),
                (rect[2] - rect[0]) + 16, (rect[3] - rect[1]) + 16,
                f"{PREFIX}-{i + 1:02d}-zoom.png", scale=4)
        info["step"] = i + 1
        info["ring"] = ring_stats(rect) if len(rect) == 4 else {}
        steps.append(info)
        print(json.dumps(info, ensure_ascii=False))
    with open(f"{PREFIX}-order.json", "w", encoding="utf-8") as f:
        json.dump({"steps": steps, "taken_at_utc": time.strftime(
            "%Y-%m-%dT%H:%M:%SZ", time.gmtime())}, f, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
