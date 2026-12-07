"""Re-read the system.getStatus raw response and parse it (WebView2 exposes the
<pre> text with literal \\n escapes)."""

import json
import os
import re
import time

import uiautomation as uia

from uia_common import click_mouse, collect, now, observe, tree_text, write_json

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000), "Tauri window not found"
RESULTS = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "logs", "scenario03-results.json"
)


def button(name):
    items = collect(WINDOW, lambda c, n=name: c.ControlType == 50000 and c.Name == n)
    assert items, "button not found: %s" % name
    return items[0]


def raw_response():
    best = None
    for line in tree_text(WINDOW, max_depth=26, limit=4200).splitlines():
        match = re.search(r"name='(.*?)' class=", line)
        if match and match.group(1).startswith("{"):
            best = match.group(1)
    return best


click_mouse(button("Dev / Diagnostics"))
time.sleep(1.0)
click_mouse(button("Invoke system.getStatus"))
time.sleep(1.2)
raw = raw_response()
normalized = raw.replace("\\n", "\n").replace('\\"', '"')
parsed = json.loads(normalized)

with open(RESULTS, "r", encoding="utf-8") as handle:
    results = json.load(handle)
results["get_status"] = {
    "raw_response": raw,
    "raw_response_normalized": normalized,
    "daemon_state": parsed.get("daemon_state"),
    "db_state": parsed.get("db_state"),
    "active_runs": parsed.get("active_runs"),
    "correlation_id": parsed.get("correlation_id"),
    "observed_at_utc": now(),
}
write_json("scenario03-results.json", results)
observe("scenario03 getStatus parsed", [json.dumps(results["get_status"], ensure_ascii=False)])
print(json.dumps({key: results["get_status"][key] for key in ("daemon_state", "db_state", "active_runs", "correlation_id")}, ensure_ascii=False))
