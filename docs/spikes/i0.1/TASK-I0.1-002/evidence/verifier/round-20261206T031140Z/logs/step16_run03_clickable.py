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
runs=[]
def find(x):
    if x.ControlTypeName=='ButtonControl' and (x.Name or '')=='Run': runs.append(x)
    try:
      for c in x.GetChildren(): find(c)
    except Exception: pass
find(content)
b=runs[2]
print('enabled',b.IsEnabled,'offscreen',b.IsOffscreen,'rect',b.BoundingRectangle)
try: print('clickable',b.GetClickablePoint())
except Exception as e: print('no clickable',e)
pt=b.GetClickablePoint()
auto.Click(pt[0],pt[1])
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
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'13-scenario03-result.png')
