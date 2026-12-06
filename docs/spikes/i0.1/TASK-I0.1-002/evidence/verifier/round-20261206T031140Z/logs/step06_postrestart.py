# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('exists',win.Exists(8,1),'pid',win.ProcessId)
win.SetActive(); win.SetFocus(); time.sleep(1)
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
sb=doc.GroupControl(searchDepth=3,ClassName='statusbar')
def texts(x,out):
    if x.ControlTypeName=='TextControl' and x.Name: out.append(x.Name)
    try:
      for c in x.GetChildren(): texts(c,out)
    except Exception: pass
out=[]; texts(sb,out); print('SB:',out)
content=doc.GroupControl(searchDepth=6,ClassName='content')
out=[]; texts(content,out)
for t in out:
    if 'Registered' in t or 'Discovery' in t or 'ADAPTER' in t:
        print('C|',t[:500])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'05-harness-post-restart.png')
