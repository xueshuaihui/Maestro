# -*- coding: utf-8 -*-
import sys, time, glob, os, shutil
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T034852Z'])
RUNS=BS.join(['C:','Users','xuesh','AppData','Roaming','com.maestro.spike.i0.1-009','runs'])
SC='CLIENT-TASK-I0.1-002-03'
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('win',win.Exists(5,1),win.ProcessId if win.Exists(1,1) else None)
win.SetActive(); win.SetFocus(); time.sleep(1)
print('rect',win.BoundingRectangle)
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
targets=[]
def find_text(x):
    if x.ControlTypeName=='TextControl' and (x.Name or '')==SC: targets.append(x)
    try:
        for c in x.GetChildren(): find_text(c)
    except Exception: pass
find_text(content)
print('targets',len(targets))
if targets:
    r=targets[0].BoundingRectangle
    print('text rect',r)
    auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2); time.sleep(1.5)
btn=doc.ButtonControl(searchDepth=30,Name='Run selected')
print('runselected',btn.Exists(3,1),btn.BoundingRectangle if btn.Exists(1,1) else None)
before=set(glob.glob(RUNS+BS+'run-*.json'))
if btn.Exists(2,1):
    r=btn.BoundingRectangle
    auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2)
    print('clicked Run selected',time.strftime('%H:%M:%S'))
final=None
for i in range(60):
    time.sleep(3)
    new=set(glob.glob(RUNS+BS+'run-*.json'))-before
    if new:
        f=sorted(new)[-1]
        import json
        d=json.load(open(f,encoding='utf-8'))
        if d.get('scenario_id')==SC:
            final=d.get('outcome'); status=d.get('actual','')[:200]; break
print('final',final,'after',(i+1)*3,'s')
print('actual snippet:',status if final else 'no run json')
for f in sorted(set(glob.glob(RUNS+BS+'run-*.json'))-before):
    dst=ROUND+BS+'logs'+BS+os.path.basename(f).replace('run-','run-sc3-')
    shutil.copyfile(f,dst); print('copied',dst)
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'11-scenario03-result2.png')
print('shot ok')
