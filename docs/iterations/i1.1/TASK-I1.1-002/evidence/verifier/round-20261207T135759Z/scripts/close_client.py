"""Close the current client window via its real close button, wait for exit.

Used for the scenario-01 'close then reopen' step before the logged relaunch.
"""

import time

import uiautomation as uia

from uia_common import collect, find_window, now, observe, write_json

window = find_window(timeout=5.0)
payload = {"step": "scenario01-close", "observed_at_utc": now()}
if window is None:
    payload["window_present"] = False
else:
    payload["window_present"] = True
    payload["pid"] = window.ProcessId
    buttons = collect(window, lambda c: c.ControlType == 50000 and c.Name == "关闭")
    payload["close_button_found"] = bool(buttons)
    if buttons:
        window.SetActive()
        time.sleep(0.3)
        buttons[0].Click()
    deadline = time.monotonic() + 20.0
    while time.monotonic() < deadline and find_window(timeout=0.5) is not None:
        time.sleep(0.3)
    payload["window_gone"] = find_window(timeout=1.0) is None
payload["closed_at_utc"] = now()
write_json("scenario01-close.json", payload)
observe("scenario01 close", [str(payload)])
print(payload)
