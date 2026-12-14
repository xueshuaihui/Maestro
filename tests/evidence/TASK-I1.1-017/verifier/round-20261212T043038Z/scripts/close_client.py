"""Close the real Maestro Desktop Client through its title-bar close button.

Used to end a verification session cleanly: real mouse input on the window
chrome, then a bounded wait confirming that both the app and the daemon it
spawned are gone (no orphan daemon).

Usage: python close_client.py <round_dir>
"""

import json
import os
import subprocess
import sys
import time

import uiautomation as auto

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import health_read  # noqa: E402
import winctrl  # noqa: E402

import ctypes  # noqa: E402


def utc():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def epoch_ms():
    return int(time.time() * 1000)


def maestro_pids():
    r = subprocess.run(["tasklist", "/FI", "IMAGENAME eq maestro-desktop.exe", "/FO", "CSV"],
                       capture_output=True, text=True, timeout=30)
    pids = []
    for line in (r.stdout or "").splitlines()[1:]:
        parts = [p.strip('"') for p in line.split('","')]
        if len(parts) >= 2 and parts[1].isdigit():
            pids.append(int(parts[1]))
    return pids


def find_close_button(win):
    """The TitleBar close button is named 关闭 in the zh-CN caption."""
    stack = [(win, 0)]
    while stack:
        ctrl, depth = stack.pop()
        if depth > 6:
            continue
        try:
            if ctrl.ControlTypeName == "ButtonControl" and (ctrl.Name or "") in ("关闭", "Close"):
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


def main():
    round_dir = sys.argv[1] if len(sys.argv) > 1 else "."
    out_path = os.path.join(round_dir, "process", "close-session.json")

    before = maestro_pids()
    health_before = health_read.read()

    win = winctrl.get_window()
    ctypes.windll.user32.SetForegroundWindow(win.NativeWindowHandle)
    time.sleep(0.8)
    btn = find_close_button(win)
    if btn is None:
        raise SystemExit("close button not found")

    r = btn.BoundingRectangle
    x, y = (r.left + r.right) // 2, (r.top + r.bottom) // 2
    clicked_at = utc()
    clicked_ms = epoch_ms()
    auto.Click(x, y, waitTime=0.05)

    timeline = []
    gone_at = None
    deadline = time.time() + 20
    while time.time() < deadline:
        pids = maestro_pids()
        timeline.append({"at_utc": utc(), "at_ms": epoch_ms(), "pids": pids})
        if not pids:
            gone_at = utc()
            break
        time.sleep(0.5)

    report = {
        "before_pids": before,
        "health_before_close": health_before,
        "close_button": {"name": btn.Name, "rect": [r.left, r.top, r.right, r.bottom],
                         "point": [x, y]},
        "clicked_at_utc": clicked_at,
        "clicked_at_ms": clicked_ms,
        "all_processes_gone_at_utc": gone_at,
        "timeline": timeline,
        "orphan_daemon": bool(maestro_pids()),
    }
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(report, fh, ensure_ascii=False, indent=1)
    print(json.dumps({"out": out_path, "before": before, "gone_at": gone_at,
                      "orphan_daemon": report["orphan_daemon"]}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
