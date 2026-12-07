"""Scenario 01 / step 1: real cold start from the Windows Start menu app tile.

Launch context matters: the app must be started by the shell (Start menu tile
click through UIA), never by Start-Process/subprocess from the agent, otherwise
WebView2 creates no renderer on this host.
"""

import json
import os
import time

import uiautomation as uia

from uia_common import (
    BASE,
    WINDOW_NAME,
    collect,
    find_window,
    now,
    observe,
    screenshot,
    text_count,
    walk,
    write_json,
)

NAV = [
    "启动与资源", "需求工作台", "执行中心", "团队库", "工作流库", "员工档案", "角色库",
    "产物与事件", "项目与仓库", "研发计划", "工作区与集成", "缺陷与返工", "运行队列", "系统设置",
]

trace = []
start_utc = now()
t0 = time.monotonic()
uia.SendKeys("{WIN}")
time.sleep(0.9)
uia.SendKeys("Maestro Desktop Client", interval=0.02)
time.sleep(1.8)

suggestions = collect(
    uia.GetRootControl(),
    lambda c: "Maestro Desktop Client, 应用" in (c.Name or "") and "按右键查看选项" in (c.Name or ""),
)
all_named = [
    (c.Name, int(c.ControlType)) for c in uia.GetRootControl().GetChildren() if c.Name
]
if not suggestions:
    observe("scenario01 launch FAILED: no start-menu app suggestion", ["root=%s" % all_named])
    raise SystemExit("start menu suggestion not found")
trace.append("start_menu_suggestion=%r" % suggestions[0].Name)
trace.append("start_menu_suggestion_rect=%s" % suggestions[0].BoundingRectangle)
suggestions[0].Click()
click_utc = now()
trace.append("click_utc=%s" % click_utc)
trace.append("click_offset_ms=%d" % int((time.monotonic() - t0) * 1000))

window = find_window(timeout=45.0)
if window is None:
    observe("scenario01 launch FAILED: window not found", trace)
    raise SystemExit("app window not found")
window_found = time.monotonic()
window_found_utc = now()
trace.append("window_found_utc=%s" % window_found_utc)
trace.append("click_to_window_ms=%d" % int((window_found - t0) * 1000))
trace.append(
    "window_name=%r class=%r pid=%s rect=%s"
    % (window.Name, window.ClassName, window.ProcessId, window.BoundingRectangle)
)

deadline = time.monotonic() + 40.0
missing = NAV[:]
while time.monotonic() < deadline:
    raw = "\n".join(walk(window, max_depth=20, limit=2600))
    missing = [label for label in NAV if label not in raw]
    if not missing:
        break
    time.sleep(0.3)
interactive = time.monotonic()

texts = text_count(window)
trace.append("interactive_utc=%s" % now())
trace.append("cold_start_to_interactive_ms=%d" % int((interactive - t0) * 1000))
trace.append("click_to_interactive_ms=%d" % int((interactive - window_found) * 1000))
trace.append("missing_navigation=%s" % json.dumps(missing, ensure_ascii=False))
trace.append("uia_text_count=%d" % texts)
trace.append("ui_tree_head:")
trace.extend(walk(window, max_depth=20, limit=2600)[:120])
shot = screenshot(window, "01-cold-start-ready.png")
trace.append("screenshot=%s" % shot["path"])
observe("scenario01 cold start via start menu app tile", trace)

write_json(
    "scenario01-launch.json",
    {
        "method": "Windows Start menu search result app tile clicked through UIA (shell launch)",
        "launch_started_utc": start_utc,
        "click_utc": click_utc,
        "window_found_utc": window_found_utc,
        "cold_start_to_interactive_ms": int((interactive - t0) * 1000),
        "click_to_window_ms": int((window_found - t0) * 1000),
        "click_to_interactive_ms": int((interactive - window_found) * 1000),
        "missing_navigation": missing,
        "uia_text_count": texts,
        "window_title": window.Name,
        "window_class": window.ClassName,
        "window_pid": window.ProcessId,
        "screenshot": shot,
    },
)
print("pid=%s class=%s" % (window.ProcessId, window.ClassName))
print("cold_start_to_interactive_ms=%d" % int((interactive - t0) * 1000))
print("uia_text_count=%d" % texts)
print("missing=%s" % missing)
