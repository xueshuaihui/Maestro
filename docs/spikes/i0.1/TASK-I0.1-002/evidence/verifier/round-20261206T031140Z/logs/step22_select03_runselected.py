# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
# find text control with scenario 03 id and click it
targets=[]
def find_text(x):
    if x.ControlTypeName=='TextControl' and (x.Name or '')=='CLIENT-TASK-I0.1-002-03': targets.append(x)
    try:
      for c in x.GetChildren(): find_text(c)
    except Exception: pass
find_text(content)
print('targets',len(targets))
if targets:
    r=targets[0].BoundingRectangle
    print('text rect',r)
    auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2)
    time.sleep(1)
# click Run selected button if present
btn=doc.ButtonControl(searchDepth=30,Name='Run selected')
print('runselected',btn.Exists(3,1),btn.BoundingRectangle if btn.Exists(1,1) else None)
if btn.Exists(2,1):
    r=btn.BoundingRectangle
    auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2)
    print('clicked Run selected',time.strftime('%H:%M:%S'))
time.sleep(8)
texts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: texts.append(d.Name)
    try:
      for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
started=False
for t in texts:
    if t=='CLIENT-TASK-I0.1-002-03': started=True
    if started: print('T|',t[:1200])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'18-scenario03-result.png')
