# Recreated verbatim (original temp copy deleted during cleanup).
# Navigate to Scenario Loader, dump texts, screenshot.
# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-003','docs','spikes','i0.1','TASK-I0.1-003','evidence','verifier','round-20261206T061912Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
nav.ButtonControl(searchDepth=3, Name='Scenario Loader').Click(simulateMove=False); time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
texts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: texts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
print('text count', len(texts))
for t in texts: print('T|', t[:300])
# also dump edit fields / combo boxes with values
def grab_edit(d, depth=0):
    if d.ControlTypeName in ('EditControl','ComboBoxControl','DocumentControl'):
        try: print('E|', d.ControlTypeName, '|value=', d.GetValuePattern().Value[:300])
        except Exception as e: print('E|', d.ControlTypeName, '|noValue', e)
    try:
        for c in d.GetChildren(): grab_edit(c, depth+1)
    except Exception: pass
grab_edit(content)
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'02-loader-initial.png')
print('shot ok')
