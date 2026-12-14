"""Graceful UI exit for the TASK-I1.1-017 round.

Clicks the real window close button (hardware mouse) and records what happens to
the client process, the real `--daemon` child and runtime/daemon.json.
"""
import json
import time

import s17
import uiautomation as auto
import winctrl

before = {
    "at_utc": s17.utc(),
    "procs": s17.maestro_procs(),
    "tasklist": s17.tasklist_all(),
    "publication": s17.publication(),
    "health": s17.health(s17.dom("close-before")),
}
win = winctrl.get_window()
r = win.BoundingRectangle
# Windows 11 caption buttons: the close box sits ~22 px from the right edge.
x, y = r.right - 26, r.top + 15
auto.SetCursorPos(x, y)
time.sleep(0.3)
auto.Click(x, y, waitTime=0.05)
clicked = {"point": [x, y], "window_rect": [r.left, r.top, r.right, r.bottom], "at_utc": s17.utc()}

deadline = time.time() + 40
gone = False
while time.time() < deadline:
    procs = s17.maestro_procs()
    if not procs:
        gone = True
        break
    time.sleep(0.5)

after = {
    "at_utc": s17.utc(),
    "client_exited": gone,
    "procs": s17.maestro_procs(),
    "tasklist": s17.tasklist_all(),
    "publication": s17.publication(),
    "publication_redacted": s17.redact(s17.publication().get("doc")),
}
payload = {"before": {**before, "publication_redacted": s17.redact(before["publication"].get("doc"))},
           "click": clicked, "after": after}
s17.save_json("process/close-timeline.json", payload)
print(json.dumps({"clicked": clicked, "client_exited": gone,
                  "remaining_procs": after["procs"],
                  "publication_stopped": (after["publication"].get("doc") or {}).get("stopped"),
                  "publication_pid": (after["publication"].get("doc") or {}).get("pid")},
                 ensure_ascii=False, indent=1))
