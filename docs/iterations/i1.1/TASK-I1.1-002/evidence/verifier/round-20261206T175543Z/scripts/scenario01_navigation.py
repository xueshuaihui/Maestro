import json
import os
import time

import uiautomation as uia

from uia_helpers import now, observe, screenshot, walk

NAV = [
    "启动与资源", "需求工作台", "执行中心", "团队库", "工作流库", "员工档案", "角色库",
    "产物与事件", "项目与仓库", "研发计划", "工作区与集成", "缺陷与返工", "运行队列", "系统设置",
]
WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")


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


def tree_text():
    return "\n".join(walk(WINDOW, max_depth=20, limit=2400))


def selected_and_title(label):
    raw = tree_text()
    selected = [
        line.strip()
        for line in raw.splitlines()
        if "name='%s'" % label in line and "ant-menu-item-selected" in line
    ]
    titles = [
        line.strip()
        for line in raw.splitlines()
        if "name='%s'" % label in line and "ant-typography" in line
    ]
    return selected, titles, "Loading…" in raw or "Loading..." in raw


assert WINDOW.Exists(5, 1000), "Tauri main window not found"
results = []
for label in NAV:
    items = collect(WINDOW, lambda c, l=label: c.ControlType == 50011 and c.Name == l)
    assert items, "navigation item not found: %s" % label
    items[0].Click()
    deadline = time.monotonic() + 6.0
    selected, titles, loading = selected_and_title(label)
    while time.monotonic() < deadline and (not selected or not titles):
        time.sleep(0.2)
        selected, titles, loading = selected_and_title(label)
    results.append(
        {
            "label": label,
            "clicked": True,
            "selected_menu_item": bool(selected),
            "content_heading": bool(titles),
            "loading_visible_after_click": loading,
            "observed_at_utc": now(),
        }
    )

# Return to a known route, then exercise Alt+Left / Alt+Right.
work_items = collect(WINDOW, lambda c: c.ControlType == 50011 and c.Name == "需求工作台")[0]
work_items.Click()
time.sleep(0.6)
before = selected_and_title("需求工作台")
WINDOW.SetFocus()
uia.SendKeys("%{LEFT}")
time.sleep(0.8)
raw_back = tree_text()
back_title = [label for label in NAV if "name='%s'" % label in raw_back and "ant-typography" in raw_back]
uia.SendKeys("%{RIGHT}")
time.sleep(0.8)
raw_forward = tree_text()
forward_title = [label for label in NAV if "name='%s'" % label in raw_forward and "ant-typography" in raw_forward]

observe(
    "scenario01 14-nav clicks",
    [json.dumps(item, ensure_ascii=False) for item in results]
    + ["before_route_need_workbench_selected=%s" % bool(before[0]), "alt_left_heading_candidates=%s" % back_title, "alt_right_heading_candidates=%s" % forward_title],
)
png = screenshot(WINDOW, "01-navigation-route-checked.png")
with open(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "logs", "scenario01-nav-results.json"), "w", encoding="utf-8") as handle:
    json.dump(
        {
            "nav_results": results,
            "alt_left_heading_candidates": back_title,
            "alt_right_heading_candidates": forward_title,
            "screenshot": png,
        },
        handle,
        ensure_ascii=False,
        indent=2,
    )
print("nav_clicked=%d" % len(results))
print("all_selected=%s" % all(item["selected_menu_item"] for item in results))
print("all_heading=%s" % all(item["content_heading"] for item in results))
print("alt_left=%s alt_right=%s" % (back_title, forward_title))
