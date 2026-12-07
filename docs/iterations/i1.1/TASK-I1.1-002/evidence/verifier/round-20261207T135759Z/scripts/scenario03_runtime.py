"""Scenario 03: no simulated run state — build identity, real IPC, run queue."""

import json
import re
import time

import uiautomation as uia

from uia_common import click_mouse, collect, now, observe, save_tree, screenshot, tree_text, write_json

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000), "Tauri window not found"
EXPECTED_COMMIT = "b23054fd0ef388da8cdf3ca7987d22dd361e2b14"
EXPECTED_SHORT = "b23054f"
LOGS = []


def button(name):
    items = collect(WINDOW, lambda c, n=name: c.ControlType == 50000 and c.Name == n)
    assert items, "button not found: %s" % name
    return items[0]


def tree():
    return tree_text(WINDOW, max_depth=26, limit=4200)


def field_value(raw, label):
    lines = raw.splitlines()
    for index, line in enumerate(lines):
        if "name='%s'" % label in line:
            for candidate in lines[index + 1 : index + 6]:
                match = re.search(r"name='(.*?)' class=", candidate)
                if match and match.group(1) not in ("", label):
                    return match.group(1)
    return None


def raw_response(raw=None):
    raw = raw if raw is not None else tree()
    best = None
    for line in raw.splitlines():
        match = re.search(r"name='(.*?)' class=", line)
        if not match:
            continue
        value = match.group(1)
        if value.startswith("{"):
            best = value
    return best


def wait_for_value(label, timeout=10.0):
    deadline = time.monotonic() + timeout
    raw = tree()
    while time.monotonic() < deadline:
        value = field_value(raw, label)
        if value not in (None, "", "pending"):
            return value, raw
        time.sleep(0.25)
        raw = tree()
    return field_value(raw, label), raw


results = {"observed_at_utc": now(), "expected_commit": EXPECTED_COMMIT}

click_mouse(button("Dev / Diagnostics"))
time.sleep(1.0)

click_mouse(button("Invoke system.getVersion"))
product_version, raw = wait_for_value("Product Version")
contract_version = field_value(raw, "Version Contract")
results["get_version"] = {
    "product_version": product_version,
    "contract_version": contract_version,
    "raw_response": raw_response(raw),
    "observed_at_utc": now(),
}

click_mouse(button("Invoke system.getStatus"))
time.sleep(1.0)
raw = tree()
status_raw = raw_response(raw)
parsed = {}
try:
    parsed = json.loads(status_raw)
except Exception as exc:
    results["get_status_parse_error"] = str(exc)
results["get_status"] = {
    "raw_response": status_raw,
    "daemon_state": parsed.get("daemon_state"),
    "db_state": parsed.get("db_state"),
    "active_runs": parsed.get("active_runs"),
    "correlation_id": parsed.get("correlation_id"),
    "observed_at_utc": now(),
}

raw = tree()
fields = {
    label: field_value(raw, label)
    for label in [
        "App",
        "Version",
        "Build Channel",
        "Commit",
        "Build ID",
        "Contract Version",
        "Data Source",
        "Mock Mode",
    ]
}
build_id = fields.get("Build ID") or ""
results["build_runtime"] = {
    "fields": fields,
    "commit_matches_tested_head": fields.get("Commit") == EXPECTED_COMMIT,
    "build_id_format_ok": bool(re.match(r"^[0-9a-f]+-[0-9a-f]{7}$", build_id)),
    "build_id_short_commit_matches": build_id.endswith("-" + EXPECTED_SHORT),
    "data_source_real": fields.get("Data Source") == "TAURI_IPC_REAL",
    "mock_mode_disabled": fields.get("Mock Mode") == "DISABLED",
    "tree_file": save_tree(WINDOW, "scenario03-tree-build-runtime.txt"),
}
rect = WINDOW.BoundingRectangle
uia.SetCursorPos(int((rect.left + rect.right) / 2), int((rect.top + rect.bottom) / 2))
uia.WheelDown(wheelTimes=10, interval=0.03, waitTime=0.5)
time.sleep(0.4)
results["build_runtime"]["screenshot"] = screenshot(WINDOW, "03-build-runtime.png")

click_mouse(collect(WINDOW, lambda c: c.ControlType == 50011 and c.Name == "运行队列")[0])
time.sleep(1.0)
raw = tree()
sample_tokens = ["Running", "Prepared", "Starting", "Waiting Input", "Ready"]
results["run_queue"] = {
    "no_run_data_text": "NO_RUN_DATA" in raw,
    "active_runs_zero": "active_runs=0" in raw,
    "sample_rows_present": [token for token in sample_tokens if token in raw],
    "tree_file": save_tree(WINDOW, "scenario03-tree-run-queue.txt"),
    "screenshot": screenshot(WINDOW, "03-run-queue.png"),
    "observed_at_utc": now(),
}

write_json("scenario03-results.json", results)
observe("scenario03 build & runtime + run queue", [json.dumps(results, ensure_ascii=False)])
print(
    json.dumps(
        {
            "commit": fields.get("Commit"),
            "build_id": build_id,
            "data_source": fields.get("Data Source"),
            "mock_mode": fields.get("Mock Mode"),
            "status_cid": parsed.get("correlation_id"),
            "active_runs": parsed.get("active_runs"),
            "run_queue": results["run_queue"]["no_run_data_text"],
            "samples": results["run_queue"]["sample_rows_present"],
        },
        ensure_ascii=False,
    )
)
