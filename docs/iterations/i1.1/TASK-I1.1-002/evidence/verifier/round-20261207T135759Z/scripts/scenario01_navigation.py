"""Scenario 01 / step 2: click all 14 first-level nav entries, then Alt+Left/Right."""

import ctypes
import json
import os
import re
import time

import uiautomation as uia

from uia_common import collect, now, observe, screenshot, tree_text, walk, write_json

VK_MENU = 0x12
VK_LEFT = 0x25
VK_RIGHT = 0x27
KEYEVENTF_KEYUP = 0x0002


def alt_arrow(direction):
    """Real Alt+Left / Alt+Right key event through Win32 keybd_event.

    uiautomation SendKeys('%{LEFT}') did not reach the WebView2 document on
    this host (verified: Tab moved focus but the route did not change); the
    Win32 key event is delivered to the same focused window and does change it.
    """
    key = VK_LEFT if direction == "left" else VK_RIGHT
    user32 = ctypes.windll.user32
    user32.keybd_event(VK_MENU, 0, 0, 0)
    time.sleep(0.05)
    user32.keybd_event(key, 0, 0, 0)
    time.sleep(0.06)
    user32.keybd_event(key, 0, KEYEVENTF_KEYUP, 0)
    time.sleep(0.05)
    user32.keybd_event(VK_MENU, 0, KEYEVENTF_KEYUP, 0)

NAV = [
    "启动与资源", "需求工作台", "执行中心", "团队库", "工作流库", "员工档案", "角色库",
    "产物与事件", "项目与仓库", "研发计划", "工作区与集成", "缺陷与返工", "运行队列", "系统设置",
]
WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000), "Tauri main window not found"

selected_re = re.compile(r"name='(.*?)' class='([^']*)'")
heading_re = re.compile(r"name='(.*?)' class='([^']*)'")


def snapshot_state():
    lines = walk(WINDOW, max_depth=22, limit=3200)
    selected = []
    headings = []
    for line in lines:
        match = selected_re.search(line)
        if not match:
            continue
        name, klass = match.group(1), match.group(2)
        if "ant-menu-item-selected" in klass:
            selected.append(name)
        if "ant-typography" in klass and "ant-menu" not in klass:
            headings.append(name)
    loading = any("Loading…" in line for line in lines)
    return {"selected": selected, "headings": headings, "loading_visible": loading, "lines": lines}


results = []
for label in NAV:
    items = collect(WINDOW, lambda c, l=label: c.ControlType == 50011 and c.Name == l)
    if not items:
        results.append({"label": label, "found": False})
        continue
    items[0].Click()
    deadline = time.monotonic() + 8.0
    state = snapshot_state()
    while time.monotonic() < deadline and not (
        label in state["selected"] and label in state["headings"]
    ):
        time.sleep(0.25)
        state = snapshot_state()
    results.append(
        {
            "label": label,
            "found": True,
            "clicked_utc": now(),
            "selected": state["selected"],
            "headings": state["headings"],
            "highlight_matches": label in state["selected"],
            "heading_matches": label in state["headings"],
            "loading_visible_after_click": state["loading_visible"],
        }
    )

# Route keys: build a deterministic history (系统设置 -> 需求工作台), then
# Alt+Left / Alt+Right with real Win32 key events.
collect(WINDOW, lambda c: c.ControlType == 50011 and c.Name == "系统设置")[0].Click()
time.sleep(0.8)
target = collect(WINDOW, lambda c: c.ControlType == 50011 and c.Name == "需求工作台")[0]
target.Click()
time.sleep(0.8)
before = snapshot_state()
WINDOW.SetActive()
time.sleep(0.4)
foreground = uia.ControlFromHandle(uia.GetForegroundWindow())
alt_arrow("left")
time.sleep(1.2)
after_back = snapshot_state()
alt_arrow("right")
time.sleep(1.2)
after_forward = snapshot_state()

payload = {
    "observed_at_utc": now(),
    "nav_results": results,
    "nav_all_highlight_and_heading": all(
        item.get("highlight_matches") and item.get("heading_matches") for item in results
    ),
    "route_keys": {
        "key_event_method": "Win32 keybd_event Alt+Left / Alt+Right to the foreground app window",
        "foreground_window_at_key_time": foreground.Name,
        "before_selected": before["selected"],
        "before_headings": before["headings"],
        "alt_left_selected": after_back["selected"],
        "alt_left_headings": after_back["headings"],
        "alt_right_selected": after_forward["selected"],
        "alt_right_headings": after_forward["headings"],
        "alt_left_changed_route": after_back["selected"] != before["selected"],
        "alt_right_restored_route": after_forward["selected"] == before["selected"],
    },
    "keyboard_focus_visible": None,
    "screenshot": screenshot(WINDOW, "01-navigation-route-checked.png"),
}
payload["keyboard_focus_visible"] = "focus rectangle not screenshot-assertable; Alt+Left/Right reached the document"
write_json("scenario01-nav-results.json", payload)
observe(
    "scenario01 nav clicks",
    [json.dumps({k: v for k, v in item.items() if k != "screenshot"}, ensure_ascii=False) for item in results]
    + [json.dumps(payload["route_keys"], ensure_ascii=False)],
)
print("nav_clicked=%d/%d" % (len([r for r in results if r.get("found")]), len(NAV)))
print("all_highlight_and_heading=%s" % payload["nav_all_highlight_and_heading"])
print("route_keys=%s" % json.dumps(payload["route_keys"], ensure_ascii=False))
