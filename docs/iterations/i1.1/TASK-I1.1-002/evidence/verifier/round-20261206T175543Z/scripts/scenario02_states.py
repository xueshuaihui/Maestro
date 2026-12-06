import io
import json
import os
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


def tree():
    return walk(WINDOW, max_depth=22, limit=3200)


def tree_text():
    return "\n".join(tree())


def dump_tree(name):
    lines = tree()
    path = os.path.join(LOGS, "scenario02-tree-%s.txt" % name)
    with io.open(path, "w", encoding="utf-8") as handle:
        handle.write("captured_utc=%s\n" % now())
        handle.write("\n".join(lines) + "\n")
    return path


def wait_for(tokens, timeout=8.0, interval=0.04):
    deadline = time.monotonic() + timeout
    seen = []
    while time.monotonic() < deadline:
        raw = tree_text()
        seen = [token for token in tokens if token in raw]
        if len(seen) == len(tokens):
            return True, seen, raw
        time.sleep(interval)
    return False, seen, raw


results = {}
button("Dev / Diagnostics").Click()
ok, seen, raw = wait_for(["State Matrix", "Show Loading", "Show Empty", "Show Error", "Show Offline"])
assert ok, "State Matrix not reachable: %s" % seen
observe("scenario02 diagnostics entry", ["entered_utc=%s" % now(), "seen=%s" % seen, "tree_file=%s" % dump_tree("entry")])

# Loading: transient real IPC state.
loading_observed = False
loading_tree_file = None
loading_png = None
for attempt in range(6):
    button("Show Loading").Click()
    ok, seen, raw = wait_for(["Loading…"], timeout=3.0, interval=0.01)
    if ok:
        loading_observed = True
        loading_tree_file = dump_tree("loading-attempt-%d" % (attempt + 1))
        loading_png = screenshot(WINDOW, "02-loading.png")
        break
    time.sleep(0.15)
ok_ready, ready_seen, ready_raw = wait_for(["Ready"], timeout=8.0, interval=0.05)
results["loading"] = {
    "button": "Show Loading",
    "loading_text_observed": loading_observed,
    "skeleton_observed": "ant-skeleton" in (raw if loading_observed else ""),
    "ready_after_ipc": ok_ready,
    "ready_text": "Ready" if ok_ready else None,
    "tree_file": loading_tree_file,
    "screenshot": loading_png,
    "observed_at_utc": now(),
}
observe("scenario02 loading", [json.dumps(results["loading"], ensure_ascii=False)])

# Empty.
button("Show Empty").Click()
ok, seen, raw = wait_for(["No data", "No data · count 0"], timeout=8.0)
results["empty"] = {
    "button": "Show Empty",
    "texts_observed": seen,
    "fake_business_rows_observed": any(token in raw for token in ["Running", "Prepared", "Starting", "Waiting Input"]),
    "tree_file": dump_tree("empty"),
    "screenshot": screenshot(WINDOW, "02-empty.png"),
    "observed_at_utc": now(),
}
observe("scenario02 empty", [json.dumps(results["empty"], ensure_ascii=False)])

# Error.
button("Show Error").Click()
ok, seen, raw = wait_for(["Error", "code", "message", "retryable", "correlation_id", "Retry"], timeout=8.0)
results["error"] = {
    "button": "Show Error",
    "texts_observed": seen,
    "tree_file": dump_tree("error"),
    "screenshot": screenshot(WINDOW, "02-error.png"),
    "observed_at_utc": now(),
}
observe("scenario02 error", [json.dumps(results["error"], ensure_ascii=False)])

# Retry after error.
button("Retry").Click()
ok_retry, retry_seen, retry_raw = wait_for(["Ready", "product_version", "contract_version", "0.1.0", "1.2.0"], timeout=8.0)
results["error_retry"] = {
    "button": "Retry",
    "texts_observed": retry_seen,
    "returned_ready": ok_retry,
    "tree_file": dump_tree("error-retry"),
    "screenshot": screenshot(WINDOW, "02-error-retry.png"),
    "observed_at_utc": now(),
}
observe("scenario02 error retry", [json.dumps(results["error_retry"], ensure_ascii=False)])

# Offline.
button("Show Offline").Click()
ok, seen, raw = wait_for(["Offline / Daemon Disconnected", "daemon_state=DISCONNECTED", "Retry"], timeout=8.0)
results["offline"] = {
    "button": "Show Offline",
    "texts_observed": seen,
    "tree_file": dump_tree("offline"),
    "screenshot": screenshot(WINDOW, "02-offline.png"),
    "observed_at_utc": now(),
}
observe("scenario02 offline", [json.dumps(results["offline"], ensure_ascii=False)])

# Retry after offline.
button("Retry").Click()
ok_retry, retry_seen, retry_raw = wait_for(["Ready"], timeout=8.0)
results["offline_retry"] = {
    "button": "Retry",
    "texts_observed": retry_seen,
    "returned_ready": ok_retry,
    "tree_file": dump_tree("offline-retry"),
    "screenshot": screenshot(WINDOW, "02-offline-retry.png"),
    "observed_at_utc": now(),
}
observe("scenario02 offline retry", [json.dumps(results["offline_retry"], ensure_ascii=False)])

with io.open(os.path.join(LOGS, "scenario02-results.json"), "w", encoding="utf-8") as handle:
    json.dump(results, handle, ensure_ascii=False, indent=2)
print(json.dumps({k: v.get("texts_observed", v.get("loading_text_observed")) for k, v in results.items()}, ensure_ascii=False))
