"""Measure the diagnostics page Loading state duration (002 regression, read-only)."""
import json
import sys
import time

import uiautomation as auto

import shotpy

TITLE = "Maestro Desktop Client"


def walk(ctrl, depth, out):
    if depth > 30:
        return
    try:
        out.append(
            (
                ctrl.ControlTypeName,
                (ctrl.Name or "").strip(),
                ctrl.BoundingRectangle,
                ctrl.ClassName or "",
            )
        )
    except Exception:
        return
    try:
        for k in ctrl.GetChildren():
            walk(k, depth + 1, out)
    except Exception:
        pass


def snapshot(win):
    out = []
    walk(win, 0, out)
    return out


def main():
    shot = sys.argv[1] if len(sys.argv) > 1 else "screenshots/S02-08-diag-loading.png"
    win = auto.WindowControl(searchDepth=1, Name=TITLE)
    btn = None
    for ct, nm, rect, cls in snapshot(win):
        if ct == "ButtonControl" and nm == "Show Loading":
            btn = rect
            break
    if btn is None:
        raise SystemExit("Show Loading not found")
    x, y = (btn.left + btn.right) // 2, (btn.top + btn.bottom) // 2
    auto.Click(x, y, waitTime=0.0)
    t0 = time.perf_counter()

    first = None
    last = None
    saw_skeleton = False
    shot_done = False
    samples = []
    while time.perf_counter() - t0 < 4.0:
        nodes = snapshot(win)
        now = time.perf_counter() - t0
        loading = [n for n in nodes if n[0] == "TextControl" and n[1].startswith("Loading")]
        skel = [n for n in nodes if "ant-skeleton" in n[3]]
        if skel:
            saw_skeleton = True
        state = "loading" if loading else "other"
        samples.append({"t_ms": round(now * 1000), "state": state, "skeleton": bool(skel)})
        if loading:
            if first is None:
                first = now
            last = now
            if not shot_done:
                shotpy.capture_window(TITLE, shot)
                shot_done = True
        elif first is not None:
            break
    print(
        json.dumps(
            {
                "click_point": [x, y],
                "first_loading_ms": round(first * 1000) if first else None,
                "last_loading_ms": round(last * 1000) if last else None,
                "visible_ms": round((last - first) * 1000) if (first and last) else None,
                "skeleton_seen": saw_skeleton,
                "screenshot": shot if shot_done else None,
                "samples": samples[:40],
            }
        )
    )


if __name__ == "__main__":
    main()
