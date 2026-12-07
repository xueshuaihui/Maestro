import io
import json
import os
import re
import time

import uiautomation as uia

from uia_helpers import BASE, now, observe, screenshot, walk

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000), "Tauri window not found"
LOGS = os.path.join(BASE, "logs")


def collect(root, predicate):
    found = []
    stack = [root]
    while stack:
        item = stack.pop(0)
        try:
            if predicate(item):
                found.append(item)
            stack.extend(item.GetChildren())
        except Exception:
            pass
    return found


def button(name):
    items = collect(WINDOW, lambda c: c.ControlType == 50000 and c.Name == name)
    assert items, "button not found: %s" % name
    return items[0]


def nav(label):
    items = collect(WINDOW, lambda c: c.ControlType == 50011 and c.Name == label)
    assert items, "nav not found: %s" % label
    return items[0]


def tree_lines():
    return walk(WINDOW, max_depth=24, limit=3600)


def wait_for(tokens, timeout=8.0, interval=0.1):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        raw = "\n".join(tree_lines())
        seen = [token for token in tokens if token in raw]
        if len(seen) == len(tokens):
            return True, seen
        time.sleep(interval)
    return False, seen


def field_value(label):
    lines = tree_lines()
    for index, line in enumerate(lines):
        if "name='%s'" % label in line and "class=''" in line:
            for candidate in lines[index + 1 : index + 5]:
                match = re.search(r"name='(.*?)' class=", candidate)
                if match and match.group(1) != label and match.group(1) != "":
                    return match.group(1)
    return None


def raw_response():
    items = collect(
        WINDOW,
        lambda c: c.ControlType == 50020 and c.Name and ('"correlation_id"' in c.Name or '"product_version"' in c.Name),
    )
    return items[0].Name if items else None


result = {"observed_at_utc": now(), "window_pid": WINDOW.ProcessId}

button("Invoke system.getVersion").Click()
ok, seen = wait_for(["Product Version", "Version Contract", "0.1.0", "1.2.0"])
version_response = raw_response()
result["get_version"] = {
    "ui_seen": seen,
    "product_version_field": field_value("Product Version"),
    "version_contract_field": field_value("Version Contract"),
    "raw_response": version_response,
}
observe("scenario03 invoke system.getVersion", [json.dumps(result["get_version"], ensure_ascii=False)])

button("Invoke system.getStatus").Click()
ok, seen = wait_for(["daemon_state", "db_state", "active_runs", "correlation_id"])
status_response = raw_response()
result["get_status"] = {
    "ui_seen": seen,
    "raw_response": status_response,
}
try:
    parsed = json.loads(status_response)
    result["get_status"]["parsed"] = {
        "daemon_state": parsed.get("daemon_state"),
        "db_state": parsed.get("db_state"),
        "active_runs": parsed.get("active_runs"),
        "correlation_id": parsed.get("correlation_id"),
    }
except Exception as exc:
    result["get_status"]["parse_error"] = str(exc)
observe("scenario03 invoke system.getStatus", [json.dumps(result["get_status"], ensure_ascii=False)])

fields = {}
for label in ["App", "Version", "Build Channel", "Commit", "Build ID", "Contract Version", "Data Source", "Mock Mode"]:
    fields[label] = field_value(label)
result["build_runtime_fields"] = fields

rect = WINDOW.BoundingRectangle
uia.MoveTo(int((rect.left + rect.right) / 2), int((rect.top + rect.bottom) / 2))
uia.WheelDown(wheelTimes=12, interval=0.03, waitTime=0.4)
time.sleep(0.5)
result["build_runtime_screenshot"] = screenshot(WINDOW, "03-build-runtime.png")
result["build_runtime_tree_file"] = os.path.join(LOGS, "scenario03-tree-build-runtime.txt")
with io.open(result["build_runtime_tree_file"], "w", encoding="utf-8") as handle:
    handle.write("captured_utc=%s\n" % now())
    handle.write("\n".join(tree_lines()) + "\n")
observe("scenario03 Build & Runtime", [json.dumps(fields, ensure_ascii=False)])

nav("运行队列").Click()
ok, seen = wait_for(["NO_RUN_DATA", "active_runs=0"])
raw = "\n".join(tree_lines())
sample_rows = [token for token in ["Running", "Ready", "Prepared", "Starting", "Waiting Input"] if token in raw]
result["run_queue"] = {
    "ui_seen": seen,
    "sample_rows_present": sample_rows,
    "screenshot": screenshot(WINDOW, "03-run-queue.png"),
    "tree_file": os.path.join(LOGS, "scenario03-tree-run-queue.txt"),
}
with io.open(result["run_queue"]["tree_file"], "w", encoding="utf-8") as handle:
    handle.write("captured_utc=%s\n" % now())
    handle.write(raw + "\n")
observe("scenario03 run queue", [json.dumps(result["run_queue"], ensure_ascii=False)])

with io.open(os.path.join(LOGS, "scenario03-results.json"), "w", encoding="utf-8") as handle:
    json.dump(result, handle, ensure_ascii=False, indent=2)
print(json.dumps({"commit": fields.get("Commit"), "build_id": fields.get("Build ID"), "correlation": result["get_status"].get("parsed", {}).get("correlation_id"), "run_queue": result["run_queue"]["ui_seen"]}, ensure_ascii=False))
