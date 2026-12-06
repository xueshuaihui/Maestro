# Recreated verbatim (original temp copy deleted during cleanup).
# Dump scenario table statuses and result panel texts, copy newest run JSON, screenshot.
# -*- coding: utf-8 -*-
import sys, time, glob, os, shutil
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-003','docs','spikes','i0.1','TASK-I0.1-003','evidence','verifier','round-20261206T061912Z'])
RUNS=BS.join(['C:','Users','xuesh','AppData','Roaming','com.maestro.spike.i0.1-009','runs'])
SHOT=sys.argv[1] if len(sys.argv)>1 else 'dump.png'
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
txts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: txts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
started=False
for t in txts:
    if t.startswith('CLIENT-TASK'): started=True
    if started: print('T|',t[:600])
before=set(glob.glob(RUNS+BS+'run-*.json'))
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+SHOT)
print('shot ok')
