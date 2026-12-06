# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"

def dump_dlg(d, depth=0, maxd=6):
    if depth > maxd: return
    try:
        print("  "*depth + f"[{d.ControlTypeName}] Name={d.Name!r} AutoId={d.AutomationId!r} Class={d.ClassName!r}")
    except Exception:
        return
    try:
        for ch in d.GetChildren(): dump_dlg(ch, depth+1, maxd)
    except Exception: pass

# find the dialog by title fragment
dlg = auto.WindowControl(searchDepth=1, SubName='Choose a spike root')
print("by name:", dlg.Exists(3,1))
if not dlg.Exists(1,1):
    # maybe it's a Pane under root
    dlg = auto.PaneControl(searchDepth=2, SubName='Choose a spike root')
    print("by pane:", dlg.Exists(3,1))
if dlg.Exists(1,1):
    print("found:", repr(dlg.Name), dlg.ClassName, dlg.NativeWindowHandle)
    dump_dlg(dlg, 0, 8)
else:
    print("not found by either; enumerating all root children again")
    for w in auto.GetRootControl().GetChildren():
        print(f"  Name={w.Name!r} Class={w.ClassName!r} PID={w.ProcessId}")
