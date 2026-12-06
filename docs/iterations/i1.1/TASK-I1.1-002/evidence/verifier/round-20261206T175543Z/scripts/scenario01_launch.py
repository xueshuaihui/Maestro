import json
import os
import time

import uiautomation as uia

from uia_helpers import BASE, find_window, observe, now, screenshot, walk

NAV = [
    "启动与资源", "需求工作台", "执行中心", "团队库", "工作流库", "员工档案", "角色库",
    "产物与事件", "项目与仓库", "研发计划", "工作区与集成", "缺陷与返工", "运行队列", "系统设置",
]

trace = []
launch_started_utc = now()
t0 = time.monotonic()
uia.SendKeys("{WIN}")
time.sleep(0.9)
uia.SendKeys("Maestro Desktop Client", interval=0.02)
time.sleep(1.3)
search_ready = time.monotonic()
uia.SendKeys("{ENTER}")
enter_utc = now()
trace.append("launch_started_utc=%s" % launch_started_utc)
trace.append("search_ready_offset_ms=%d" % int((search_ready - t0) * 1000))
trace.append("enter_utc=%s" % enter_utc)

window = find_window(timeout=45.0)
if window is None:
    observe("scenario01 launch FAILED: window not found", trace)
    raise SystemExit("window not found")
window_found = time.monotonic()
trace.append("window_found_utc=%s" % now())
trace.append("window_found_offset_ms=%d" % int((window_found - t0) * 1000))
trace.append("window_name=%r class=%r pid=%s rect=%s" % (window.Name, window.ClassName, window.ProcessId, window.BoundingRectangle))

deadline = time.monotonic() + 30.0
missing = NAV[:]
while time.monotonic() < deadline:
    raw = "\n".join(walk(window, max_depth=16, limit=1600))
    missing = [label for label in NAV if label not in raw]
    if not missing:
        break
    time.sleep(0.4)
interactive = time.monotonic()
trace.append("interactive_utc=%s" % now())
trace.append("cold_start_to_interactive_ms=%d" % int((interactive - t0) * 1000))
trace.append("enter_to_interactive_ms=%d" % int((interactive - window_found) * 1000))
trace.append("missing_navigation=%s" % json.dumps(missing, ensure_ascii=False))
trace.append("window_title_observed=%r" % window.Name)
trace.append("ui_tree:")
trace.extend(walk(window, max_depth=16, limit=1600))
png = screenshot(window, "01-cold-start-ready.png")
trace.append("screenshot=%s" % png)
observe("scenario01 cold start", trace)
with open(os.path.join(BASE, "logs", "cold-start-timing.json"), "w", encoding="utf-8") as handle:
    json.dump(
        {
            "launch_started_utc": launch_started_utc,
            "enter_utc": enter_utc,
            "window_found_offset_ms": int((window_found - t0) * 1000),
            "enter_to_interactive_ms": int((interactive - search_ready) * 1000),
            "cold_start_to_interactive_ms": int((interactive - t0) * 1000),
            "missing_navigation": missing,
            "window_title": window.Name,
            "window_pid": window.ProcessId,
        },
        handle,
        ensure_ascii=False,
        indent=2,
    )
print("cold_start_to_interactive_ms=%d" % int((interactive - t0) * 1000))
print("missing=%s" % missing)
