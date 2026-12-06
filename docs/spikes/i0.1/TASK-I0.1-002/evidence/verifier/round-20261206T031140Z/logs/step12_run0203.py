# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
def runs_now():
    runs=[]
    def find(x):
        if x.ControlTypeName=='ButtonControl' and (x.Name or '')=='Run': runs.append(x)
        try:
          for c in x.GetChildren(): find(c)
        except Exception: pass
    find(content); return runs
def texts_now():
    texts=[]
    def grab(d):
        if d.ControlTypeName=='TextControl' and d.Name: texts.append(d.Name)
        try:
          for c in d.GetChildren(): grab(c)
        except Exception: pass
    grab(content); return texts

for idx,shot in [(1,'10-scenario02-result.png'),(2,'11-scenario03-result.png')]:
    runs=runs_now()
    print('scenario',idx+1,'runs',len(runs))
    r=runs[idx].BoundingRectangle
    auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2)
    print('clicked run',idx+1, time.strftime('%H:%M:%S'))
    time.sleep(8)
    texts=texts_now()
    sid='CLIENT-TASK-I0.1-002-0'+str(idx+1)
    started=False
    for t in texts:
        if t==sid: started=True
        if started: print('T|',t[:1000])
    auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+shot)
