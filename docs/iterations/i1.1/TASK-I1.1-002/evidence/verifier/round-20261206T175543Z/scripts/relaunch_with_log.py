import time

import uiautomation as uia

from uia_helpers import observe, now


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


def app_window():
    candidates = collect(
        uia.GetRootControl(),
        lambda c: c.Name == "Maestro Desktop Client"
        and c.ControlType in (50032, 50033)
        and c.ClassName == "Tauri Window",
    )
    return candidates[0] if candidates else None


window = app_window()
if window is not None:
    old_pid = window.ProcessId
    close_buttons = collect(window, lambda c: c.ControlType == 50000 and c.Name == "关闭")
    assert close_buttons, "window close button not found"
    close_buttons[0].Click()
    deadline = time.monotonic() + 10.0
    while time.monotonic() < deadline and app_window() is not None:
        time.sleep(0.2)
else:
    old_pid = None

cmd = (
    r'cmd.exe /c "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002'
    r'\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier'
    r'\round-20261206T175543Z\logs\launch-with-log.cmd"'
)
run = uia.WindowControl(Name="运行", ClassName="#32770")
if not run.Exists(3, 1000):
    uia.SendKeys("{WIN}r")
    time.sleep(1.0)
    run = uia.WindowControl(Name="运行", ClassName="#32770")
assert run.Exists(3, 1000), "Run dialog not found"
run.SetFocus()
uia.SendKeys(cmd, interval=0.01)
time.sleep(0.3)
uia.SendKeys("{ENTER}")
observe("relaunch installed app with stdout redirect", ["old_pid=%s" % old_pid, "submitted_utc=%s" % now(), "command=%s" % cmd])
print("submitted")
