# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
sb=doc.GroupControl(searchDepth=3,ClassName='statusbar')
def dump(x,d=0,maxd=8):
    if d>maxd:return
    try: print('['+str(x.ControlTypeName)+'] Name='+repr(x.Name)+' Class='+repr(x.ClassName))
    except Exception:return
    try:
      for c in x.GetChildren(): dump(c,d+1,maxd)
    except Exception: pass
dump(sb)
