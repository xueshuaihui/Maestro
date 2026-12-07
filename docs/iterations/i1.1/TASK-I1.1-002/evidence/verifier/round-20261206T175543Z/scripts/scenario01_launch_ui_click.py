import json
import os
import time

import uiautomation as uia

from uia_helpers import BASE, now, observe, screenshot, walk

NAV = [
    "启动与资源", "需求工作台", "执行中心", "团队库", "工作流库", "员工档案", "角色库",
    "产物与事件", "项目与仓库", "研发计划", "工作区与集成", "缺陷与返工", "运行队列", "系统设置",
]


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
if not suggestions:
    observe("scenario01 launch UI click FAILED: no app suggestion", ["root children=%s" % [c.Name for c in uia.GetRootControl().GetChildren()]])
    raise SystemExit("app suggestion not found")
trace.append("start_menu_suggestion=%r" % suggestions[0].Name)
trace.append("start_menu_suggestion_rect=%s" % suggestions[0].BoundingRectangle)
suggestions[0].Click()
click_utc = now()
trace.append("click_utc=%s" % click_utc)
trace.append("click_offset_ms=%d" % int((time.monotonic() - t0) * 1000))

window = None
deadline = time.monotonic() + 45.0
while time.monotonic() < deadline:
    candidates = collect(
        uia.GetRootControl(),
        lambda c: c.Name == "Maestro Desktop Client"
        and c.ControlType in (50032, 50033)
        and c.ClassName != "CASCADIA_HOSTING_WINDOW_CLASS",
    )
    if candidates:
        window = candidates[0]
        break
    time.sleep(0.2)
if window is None:
    observe("scenario01 launch UI click FAILED: real app window not found", trace)
    raise SystemExit("real app window not found")
window_found = time.monotonic()
trace.append("window_found_utc=%s" % now())
trace.append("click_to_window_ms=%d" % int((window_found - t0) * 1000))
trace.append("window_name=%r class=%r pid=%s rect=%s" % (window.Name, window.ClassName, window.ProcessId, window.BoundingRectangle))

deadline = time.monotonic() + 30.0
missing = NAV[:]
while time.monotonic() < deadline:
    raw = "\n".join(walk(window, max_depth=20, limit=2400))
    missing = [label for label in NAV if label not in raw]
    if not missing:
        break
    time.sleep(0.4)
interactive = time.monotonic()
trace.append("interactive_utc=%s" % now())
trace.append("cold_start_to_interactive_ms=%d" % int((interactive - t0) * 1000))
trace.append("click_to_interactive_ms=%d" % int((interactive - window_found) * 1000))
trace.append("missing_navigation=%s" % json.dumps(missing, ensure_ascii=False))
trace.append("ui_tree:")
trace.extend(walk(window, max_depth=20, limit=2400))
png = screenshot(window, "01-cold-start-ready.png")
trace.append("screenshot=%s" % png)
observe("scenario01 cold start via Start menu app tile", trace)
with open(os.path.join(BASE, "logs", "cold-start-timing.json"), "w", encoding="utf-8") as handle:
    json.dump(
        {
            "method": "Windows Start menu search result app tile clicked via UIA",
            "launch_started_utc": start_utc,
            "click_utc": click_utc,
            "window_found_offset_ms": int((window_found - t0) * 1000),
            "click_to_interactive_ms": int((interactive - window_found) * 1000),
            "cold_start_to_interactive_ms": int((interactive - t0) * 1000),
            "missing_navigation": missing,
            "window_title": window.Name,
            "window_class": window.ClassName,
            "window_pid": window.ProcessId,
        },
        handle,
        ensure_ascii=False,
        indent=2,
    )
print("window_class=%s pid=%s" % (window.ClassName, window.ProcessId))
print("cold_start_to_interactive_ms=%d" % int((interactive - t0) * 1000))
print("missing=%s" % missing)
