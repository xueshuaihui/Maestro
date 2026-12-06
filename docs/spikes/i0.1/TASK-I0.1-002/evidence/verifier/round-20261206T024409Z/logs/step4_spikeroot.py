# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

SPIKE_ROOT = r"C:/Users/xuesh/.maestro/worktrees/maestro-i0.1-002/docs/spikes/i0.1"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
nav = doc.GroupControl(searchDepth=6, ClassName='nav-rail')

def dump_dlg(d, depth=0, maxd=5):
    if depth > maxd: return
    try:
        print("  "*depth + f"[{d.ControlTypeName}] Name={d.Name!r} AutoId={d.AutomationId!r} Class={d.ClassName!r}")
    except Exception:
        return
    try:
        for ch in d.GetChildren(): dump_dlg(ch, depth+1, maxd)
    except Exception: pass

btn = nav.ButtonControl(searchDepth=3, Name='Choose spike root…')
btn.Click(simulateMove=False)
time.sleep(1.5)

dlg = auto.WindowControl(searchDepth=1, ClassName='#32770')
print("dlg exists:", dlg.Exists(5,1), dlg.Name if dlg.Exists(1,1) else '')
dump_dlg(dlg, 0, 6)
