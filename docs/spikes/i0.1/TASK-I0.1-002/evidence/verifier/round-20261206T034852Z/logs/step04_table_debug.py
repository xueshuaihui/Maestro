# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
def walk(d,depth=0):
    try:
        if d.ControlTypeName in ('TextControl','ButtonControl'):
            print('  '*depth, d.ControlTypeName, repr(d.Name)[:80], 'class=',d.ClassName)
    except Exception: return
    try:
        for c in d.GetChildren(): walk(c,depth+1)
    except Exception: pass
walk(content)
