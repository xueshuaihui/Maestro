import time

import uiautomation as uia

from uia_helpers import observe, walk

WINDOW = uia.WindowControl(Name="Maestro Desktop Client", ClassName="Tauri Window")
assert WINDOW.Exists(5, 1000)


def selected_labels():
    result = []
    for line in walk(WINDOW, max_depth=20, limit=2400):
        if "ant-menu-item-selected" in line:
            for name in ("启动与资源", "需求工作台", "执行中心", "团队库", "工作流库", "员工档案", "角色库", "产物与事件", "项目与仓库", "研发计划", "工作区与集成", "缺陷与返工", "运行队列", "系统设置"):
                if "name='%s'" % name in line:
                    result.append(name)
    return result


def content_lines():
    raw = walk(WINDOW, max_depth=20, limit=2400)
    lines = []
    inside = False
    indent = 0
    for line in raw:
        if "ant-layout-content maestro-content" in line:
            inside = True
            indent = line.index("type=")
            continue
        if inside:
            current = line.index("type=")
            if current <= indent and line.strip():
                break
            lines.append(line)
    return lines


observe(
    "scenario01 route key detail",
    ["initial_selected=%s" % selected_labels(), "initial_content=%s" % content_lines()[-8:]],
)
items = [c for c in [] ]
# Click 需求工作台 via UIA.
stack = [WINDOW]
workbench = None
while stack:
    item = stack.pop(0)
    try:
        if item.ControlType == 50011 and item.Name == "需求工作台":
            workbench = item
            break
        stack.extend(item.GetChildren())
    except Exception:
        pass
assert workbench is not None
workbench.Click()
time.sleep(0.8)
selected_before = selected_labels()
content_before = content_lines()
WINDOW.SetFocus()
uia.SendKeys("{ALT}({LEFT})")
time.sleep(1.0)
selected_back = selected_labels()
content_back = content_lines()
uia.SendKeys("{ALT}({RIGHT})")
time.sleep(1.0)
selected_forward = selected_labels()
content_forward = content_lines()
observe(
    "scenario01 route key verification",
    [
        "before=%s" % selected_before,
        "before_content=%s" % content_before[-6:],
        "after_alt_left=%s" % selected_back,
        "after_alt_left_content=%s" % content_back[-6:],
        "after_alt_right=%s" % selected_forward,
        "after_alt_right_content=%s" % content_forward[-6:],
    ],
)
print("before=%s back=%s forward=%s" % (selected_before, selected_back, selected_forward))
