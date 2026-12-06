# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
btn=nav.ButtonControl(searchDepth=3, Name='Scenario Loader')
print('btn',btn.Exists(5,1))
btn.Click(simulateMove=False); time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
texts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: texts.append(d.Name)
    try:
      for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
for t in texts:
    if 'Registered' in t or 'Discovery' in t or 'ADAPTER' in t or 'Spike root' in t or 'resolution source' in t:
        print('T|',t[:500])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'06-loader-after-restart.png')
