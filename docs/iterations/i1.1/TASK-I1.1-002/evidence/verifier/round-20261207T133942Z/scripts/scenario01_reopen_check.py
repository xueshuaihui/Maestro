"""Scenario 01 / step 4: the relaunched instance is still interactive."""

import json
import time

import uiautomation as uia

from uia_common import collect, now, observe, screenshot, tree_text, write_json

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000), "Tauri window not found"


def state():
    raw = tree_text(WINDOW, max_depth=22, limit=3200)
    selected = [
        line.split("name='")[1].split("'")[0]
        for line in raw.splitlines()
        if "ant-menu-item-selected" in line
    ]
    headings = [
        line.split("name='")[1].split("'")[0]
        for line in raw.splitlines()
        if "ant-typography" in line and "ant-menu" not in line
    ]
    return selected, headings, raw


items = collect(WINDOW, lambda c: c.ControlType == 50011 and c.Name == "需求工作台")
assert items, "nav item missing after relaunch"
items[0].Click()
time.sleep(1.0)
selected, headings, raw = state()
payload = {
    "observed_at_utc": now(),
    "window_pid": WINDOW.ProcessId,
    "clicked": "需求工作台",
    "selected": selected,
    "headings": headings,
    "interactive_after_relaunch": "需求工作台" in selected and "需求工作台" in headings,
    "loading_blocked": "Loading…" in raw,
    "uia_text_count": len([l for l in raw.splitlines() if "name=" in l and "name=''" not in l]),
    "screenshot": screenshot(WINDOW, "01-reopen-ready.png"),
}
write_json("scenario01-reopen.json", payload)
observe("scenario01 reopen interactivity", [json.dumps(payload, ensure_ascii=False)])
print(json.dumps({k: payload[k] for k in ("selected", "interactive_after_relaunch", "loading_blocked")}, ensure_ascii=False))
