# Recreated verbatim (original temp copy deleted during cleanup).
# Dump all controls under content on Scenario Loader page.
# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
def walk(d, depth=0):
    if depth>12: return
    try:
        val=''
        try: val=d.GetValuePattern().Value[:120]
        except Exception: pass
        print('C|'*1, '  '*depth, d.ControlTypeName, '|Name=', (d.Name or '')[:120], '|Class=', d.ClassName, '|AutoId=', d.AutomationId, '|val=', val)
    except Exception as e:
        print('  '*depth, 'ERR', e)
    try:
        for c in d.GetChildren(): walk(c, depth+1)
    except Exception: pass
walk(content)
