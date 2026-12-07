import time

import uiautomation as uia

from uia_helpers import observe, now

cmd = (
    r'cmd.exe /c "C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-002'
    r'\docs\iterations\i1.1\TASK-I1.1-002\evidence\verifier'
    r'\round-20261206T175543Z\logs\uninstall.cmd"'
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
observe("uninstall submitted", ["submitted_utc=%s" % now(), "command=%s" % cmd])
print("submitted_uninstall")
