"""Scenario 02: the four real route/IPC states via Dev / Diagnostics -> State Matrix.

All four state buttons are pressed with a real mouse click. Non-timing states are
judged from the full UIA tree snapshot after the click (state persists, so a tree
walk is safe); the `Loading…` residency is measured separately in
scenario02-loading-measure.py with a fast container-scoped poll.
"""

import json
import re
import time

import uiautomation as uia

from uia_common import click_mouse, collect, now, observe, save_tree, screenshot, tree_text, write_json

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000), "Tauri window not found"


def button(name):
    items = collect(WINDOW, lambda c, n=name: c.ControlType == 50000 and c.Name == n)
    assert items, "button not found: %s" % name
    return items[0]


def tree():
    return tree_text(WINDOW, max_depth=26, limit=4000)


def wait_tree(tokens, timeout=12.0):
    deadline = time.monotonic() + timeout
    raw = ""
    seen = []
    while time.monotonic() < deadline:
        raw = tree()
        seen = [token for token in tokens if token in raw]
        if len(seen) == len(tokens):
            return True, seen, raw
        time.sleep(0.25)
    return False, seen, raw


def field_value(raw, label):
    lines = raw.splitlines()
    for index, line in enumerate(lines):
        if "name='%s'" % label in line:
            for candidate in lines[index + 1 : index + 6]:
                match = re.search(r"name='(.*?)' class=", candidate)
                if match and match.group(1) not in ("", label):
                    return match.group(1)
    return None


results = {}

click_mouse(button("Dev / Diagnostics"))
ok, seen, raw = wait_tree(["Ready"], 15.0)
results["entry"] = {
    "observed_at_utc": now(),
    "state_matrix_buttons": [
        name
        for name in ["Show Loading", "Show Empty", "Show Error", "Show Offline"]
        if collect(WINDOW, lambda c, n=name: c.ControlType == 50000 and c.Name == n)
    ],
    "ready_visible_on_entry": ok,
    "tree_file": save_tree(WINDOW, "scenario02-tree-entry.txt"),
}
observe("scenario02 diagnostics entry", [json.dumps(results["entry"], ensure_ascii=False)])

# ---------------------------------------------------------------- Loading
click_mouse(button("Show Loading"))
ok, seen, raw = wait_tree(["Ready"], 10.0)
results["loading"] = {
    "observed_at_utc": now(),
    "returned_ready": ok,
    "texts_observed": seen,
    "measurement_artifact": "logs/scenario02-loading-measurement.json",
    "tree_file": save_tree(WINDOW, "scenario02-tree-after-loading.txt"),
}
observe("scenario02 loading round trip", [json.dumps(results["loading"], ensure_ascii=False)])

# ---------------------------------------------------------------- Empty
click_mouse(button("Show Empty"))
ok, seen, raw = wait_tree(["No data", "No data · count 0"], 10.0)
fake = [token for token in ["Running", "Prepared", "Starting", "Waiting Input"] if token in raw]
results["empty"] = {
    "observed_at_utc": now(),
    "texts_observed": seen,
    "no_data_count_zero": "No data · count 0" in raw,
    "fake_business_rows": fake,
    "tree_file": save_tree(WINDOW, "scenario02-tree-empty.txt"),
    "screenshot": screenshot(WINDOW, "02-empty.png"),
}
observe("scenario02 empty", [json.dumps(results["empty"], ensure_ascii=False)])

# ---------------------------------------------------------------- Error
click_mouse(button("Show Error"))
ok, seen, raw = wait_tree(["Error", "code", "message", "retryable", "correlation_id", "Retry"], 14.0)
fields = {
    "code": field_value(raw, "code"),
    "message": field_value(raw, "message"),
    "retryable": field_value(raw, "retryable"),
    "correlation_id": field_value(raw, "correlation_id"),
}
results["error"] = {
    "observed_at_utc": now(),
    "texts_observed": seen,
    "fields": fields,
    "fields_non_empty": all(
        fields.get(key) not in (None, "") for key in ("code", "message", "retryable", "correlation_id")
    ),
    "correlation_id_is_uuid": bool(
        fields.get("correlation_id")
        and re.match(
            r"^cid-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$",
            fields["correlation_id"],
        )
    ),
    "placeholder_value": fields.get("correlation_id") in ("PROBE-PENDING", "PENDING", "TODO", "n/a"),
    "retry_button_visible": "name='Retry'" in raw,
    "tree_file": save_tree(WINDOW, "scenario02-tree-error.txt"),
    "screenshot": screenshot(WINDOW, "02-error.png"),
}
observe("scenario02 error", [json.dumps(results["error"], ensure_ascii=False)])

# ---------------------------------------------------------------- Error -> Retry
click_mouse(button("Retry"))
ok, seen, raw = wait_tree(["Ready"], 14.0)
results["error_retry"] = {
    "observed_at_utc": now(),
    "texts_observed": seen,
    "returned_ready": ok,
    "version_fields": {
        "product_version": field_value(raw, "Product Version"),
        "contract_version": field_value(raw, "Version Contract"),
    },
    "tree_file": save_tree(WINDOW, "scenario02-tree-error-retry.txt"),
    "screenshot": screenshot(WINDOW, "02-error-retry.png"),
}
observe("scenario02 error retry", [json.dumps(results["error_retry"], ensure_ascii=False)])

# ---------------------------------------------------------------- Offline
click_mouse(button("Show Offline"))
ok, seen, raw = wait_tree(["Offline / Daemon Disconnected", "daemon_state=DISCONNECTED", "Retry"], 10.0)
results["offline"] = {
    "observed_at_utc": now(),
    "texts_observed": seen,
    "offline_text": "Offline / Daemon Disconnected" in raw,
    "daemon_state_disconnected": "daemon_state=DISCONNECTED" in raw,
    "retry_button_visible": "name='Retry'" in raw,
    "tree_file": save_tree(WINDOW, "scenario02-tree-offline.txt"),
    "screenshot": screenshot(WINDOW, "02-offline.png"),
}
observe("scenario02 offline", [json.dumps(results["offline"], ensure_ascii=False)])

# ---------------------------------------------------------------- Offline -> Retry
click_mouse(button("Retry"))
ok, seen, raw = wait_tree(["Ready"], 10.0)
results["offline_retry"] = {
    "observed_at_utc": now(),
    "texts_observed": seen,
    "returned_ready": ok,
    "tree_file": save_tree(WINDOW, "scenario02-tree-offline-retry.txt"),
    "screenshot": screenshot(WINDOW, "02-offline-retry.png"),
}
observe("scenario02 offline retry", [json.dumps(results["offline_retry"], ensure_ascii=False)])

write_json("scenario02-results.json", results)
summary = {key: value.get("texts_observed") for key, value in results.items() if key != "entry"}
print(json.dumps(summary, ensure_ascii=False))
print("error_fields=%s" % json.dumps(results["error"]["fields"], ensure_ascii=False))
print("offline=%s" % json.dumps(results["offline"]["texts_observed"], ensure_ascii=False))
