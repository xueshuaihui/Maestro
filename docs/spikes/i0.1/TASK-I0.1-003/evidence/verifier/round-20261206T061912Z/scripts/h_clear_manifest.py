# Recreated verbatim (original temp copy deleted during cleanup).
# Minimal: click "Clear loaded manifest" button, dump post state, screenshot.
# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-003','docs','spikes','i0.1','TASK-I0.1-003','evidence','verifier','round-20261206T061912Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
btn=doc.ButtonControl(searchDepth=30, Name='Clear loaded manifest')
print('btn exists', btn.Exists(5,1))
btn.Click(simulateMove=False)
time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
txts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: txts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
for t in txts:
    if 'loaded' in t.lower() or 'CLIENT-TASK' in t:
        print('POST|',t[:200])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'08-clear-manifest.png')
print('shot ok')
