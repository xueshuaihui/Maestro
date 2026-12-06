# Recreated verbatim (original temp copy deleted during cleanup).
# First attempt at scenario 03: click row + 'Run selected' without maximizing —
# button was found off-screen (y=3131) so the click did not trigger a run. Superseded by h_run_sc03b.py.
# -*- coding: utf-8 -*-
import sys, time, glob, os, shutil
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T041517Z'])
RUNS=BS.join(['C:','Users','xuesh','AppData','Roaming','com.maestro.spike.i0.1-009','runs'])
SC='CLIENT-TASK-I0.1-002-03'
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
nav.ButtonControl(searchDepth=3, Name='Scenario Loader').Click(simulateMove=False); time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
def texts():
    out=[]
    def grab(d):
        if d.ControlTypeName=='TextControl' and d.Name: out.append(d.Name)
        try:
            for c in d.GetChildren(): grab(c)
        except Exception: pass
    grab(content)
    return out
targets=[]
def find_text(x):
    if x.ControlTypeName=='TextControl' and (x.Name or '')==SC: targets.append(x)
    try:
        for c in x.GetChildren(): find_text(c)
    except Exception: pass
find_text(content)
print('row targets',len(targets))
if targets:
    rr=targets[0].BoundingRectangle
    print('row rect',rr)
    auto.Click((rr.left+rr.right)//2,(rr.top+rr.bottom)//2); time.sleep(1)
btn=doc.ButtonControl(searchDepth=30,Name='Run selected')
print('runselected',btn.Exists(3,1),btn.BoundingRectangle if btn.Exists(1,1) else None)
before=set(glob.glob(RUNS+BS+'run-*.json'))
if btn.Exists(2,1):
    rb=btn.BoundingRectangle
    auto.Click((rb.left+rb.right)//2,(rb.top+rb.bottom)//2)
    print('clicked Run selected',time.strftime('%H:%M:%S'))
final=None
for i in range(80):
    time.sleep(3)
    ts=texts()
    try:
        j=ts.index(SC)
        st=ts[j+3]
        if st in ('SUCCESS','FAIL','ERROR','NEEDS_HUMAN','HARNESS_OBSERVED'):
            final=st; break
    except Exception: pass
print('final status', final, 'after', (i+1)*3, 's')
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'06-run-sc03.png')
print('shot ok')
