"""Tab-order scan with real key injection (keybd_event via uiautomation.SendKeys)."""
import json
import sys
import time

import uiautomation as auto

import shotpy

TITLE = "Maestro Desktop Client"
MAX_STEPS = int(sys.argv[2]) if len(sys.argv) > 2 else 30
PREFIX = sys.argv[1] if len(sys.argv) > 1 else "../screenshots/S03-tab"


def focus_info():
    f = auto.GetFocusedControl()
    if f is None:
        return None
    try:
        r = f.BoundingRectangle
        return {
            "type": f.ControlTypeName,
            "name": (f.Name or "")[:80],
            "aid": f.AutomationId or "",
            "class": (f.ClassName or "")[:120],
            "rect": [r.left, r.top, r.right, r.bottom],
        }
    except Exception as exc:  # noqa: BLE001
        return {"error": str(exc)}


def key(k):
    auto.SendKeys(k, waitTime=0.05)


def main():
    win = auto.WindowControl(searchDepth=1, Name=TITLE)
    win.SetFocus()
    time.sleep(0.3)
    seq = []
    seen = {}
    cycish = False
    for i in range(MAX_STEPS):
        key("{Tab}")
        time.sleep(0.35)
        info = focus_info()
        if info is None:
            info = {"type": "none", "name": "", "aid": "", "class": "", "rect": []}
        keyid = (info.get("type"), info.get("name"), info.get("aid"), tuple(info.get("rect") or []))
        seq.append(dict(info, step=i + 1))
        path = f"{PREFIX}-{i + 1:02d}.png"
        shotpy.capture_window(TITLE, path)
        try:
            rects = info.get("rect") or [0, 0, 0, 0]
            if rects[2] > rects[0] and rects[3] > rects[1]:
                shotpy.capture_crop_zoom(
                    max(0, rects[0] - 8),
                    max(0, rects[1] - 8),
                    (rects[2] - rects[0]) + 16,
                    (rects[3] - rects[1]) + 16,
                    f"{PREFIX}-{i + 1:02d}-zoom.png",
                    4,
                )
        except Exception:
            pass
        if keyid in seen and i > 0:
            cycish = True
            seq[-1]["cycle_closed_at_step"] = i + 1
            seq[-1]["first_seen_step"] = seen[keyid]
            break
        seen[keyid] = i + 1
    out = {"steps": seq, "cycle_detected": cycish, "screenshots": f"{PREFIX}-01..{len(seq):02d}.png"}
    print(json.dumps(out, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
