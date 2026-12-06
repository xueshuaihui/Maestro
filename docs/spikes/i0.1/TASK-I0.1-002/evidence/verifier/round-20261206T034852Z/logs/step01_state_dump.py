# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T034852Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('win exists', win.Exists(5,1), win.ProcessId if win.Exists(1,1) else None)
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
texts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: texts.append(d.Name)
    if d.ControlTypeName=='ButtonControl': texts.append('BTN:'+str(d.Name))
    try:
      for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
for i,t in enumerate(texts):
    print(i,'|',t[:300])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'01-initial-state.png')
print('shot ok')
