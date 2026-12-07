"""Measure the visible dwell time of the `Loading…` panel state.

Clicks `Show Loading` with real mouse input, then samples the UIA panel-state
text until it leaves `loading`, capturing a screenshot at ~150 ms.
"""
import json
import sys
import time

import uiautomation as auto

import shotpy

STATES = {"pending", "loading", "ready", "empty", "error", "disabled", "conflict", "offline"}
TITLE = "Maestro Desktop Client"


def state_nodes(win):
    found = []
    for c in win.GetChildren():
        pass

    def rec(ctrl, depth):
        if depth > 30:
            return
        try:
            nm = (ctrl.Name or "").strip()
            ct = ctrl.ControlTypeName
            r = ctrl.BoundingRectangle
        except Exception:
            return
        if ct == "TextControl" and nm.lower() in STATES:
            found.append((nm, r))
        try:
            for k in ctrl.GetChildren():
                rec(k, depth + 1)
        except Exception:
            pass

    rec(win, 0)
    return found


def find_button(win, name):
    def rec(ctrl, depth):
        if depth > 30:
            return None
        try:
            if ctrl.ControlTypeName == "ButtonControl" and (ctrl.Name or "") == name:
                return ctrl
        except Exception:
            return None
        try:
            for k in ctrl.GetChildren():
                got = rec(k, depth + 1)
                if got is not None:
                    return got
        except Exception:
            pass
        return None

    return rec(win, 0)


def main():
    shot_path = sys.argv[1] if len(sys.argv) > 1 else "screenshots/S02-loading.png"
    win = auto.WindowControl(searchDepth=1, Name=TITLE)
    btn = find_button(win, "Show Loading")
    if btn is None:
        raise SystemExit("Show Loading not found")
    r = btn.BoundingRectangle
    x, y = (r.left + r.right) // 2, (r.top + r.bottom) // 2
    auto.Click(x, y, waitTime=0.0)
    t0 = time.perf_counter()

    samples = []
    shot_done = False
    dwell_start = None
    dwell_end = None
    while time.perf_counter() - t0 < 8.0:
        nodes = state_nodes(win)
        now = time.perf_counter() - t0
        cur = None
        for nm, rect in nodes:
            if rect.top > r.bottom - 10:
                cur = nm
                break
        samples.append({"t_ms": round(now * 1000), "state": cur})
        if cur is not None and cur.lower() == "loading":
            if dwell_start is None:
                dwell_start = now
            if not shot_done and now > 0.12:
                shotpy.capture_window(TITLE, shot_path)
                shot_done = True
        elif dwell_start is not None and dwell_end is None:
            if cur is not None and cur.lower() != "loading":
                dwell_end = now
                break
        if now > 3.0 and dwell_start is None:
            break

    print(
        json.dumps(
            {
                "click_point": [x, y],
                "first_loading_ms": round(dwell_start * 1000) if dwell_start else None,
                "left_loading_ms": round(dwell_end * 1000) if dwell_end else None,
                "dwell_ms": round((dwell_end - dwell_start) * 1000) if (dwell_start and dwell_end) else None,
                "screenshot": shot_path if shot_done else None,
                "samples": samples,
            },
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    main()
