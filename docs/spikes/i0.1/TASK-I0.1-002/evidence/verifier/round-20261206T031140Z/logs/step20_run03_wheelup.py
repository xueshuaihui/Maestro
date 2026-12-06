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
r=content.BoundingRectangle
print('content',r)
# wheel up over the left checklist column, far from the result panel
auto.MoveTo(r.left+200, r.top+300, waitTime=0.3)
auto.WheelUp(10, waitTime=0.2)
time.sleep(1)
runs=[]
def find(x):
    if x.ControlTypeName=='ButtonControl' and (x.Name or '')=='Run': runs.append(x)
    try:
      for c in x.GetChildren(): find(c)
    except Exception: pass
find(content)
print('rects',[str(b.BoundingRectangle) for b in runs])
print('offscreen',[b.IsOffscreen for b in runs])
b=runs[2]; r2=b.BoundingRectangle
print('clickable',b.GetClickablePoint())
pt=b.GetClickablePoint()
if pt and pt[2]: auto.Click(pt[0],pt[1])
else: auto.Click((r2.left+r2.right)//2,(r2.top+r2.bottom)//2)
print('clicked',time.strftime('%H:%M:%S'))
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
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'16-scenario03-result.png')
