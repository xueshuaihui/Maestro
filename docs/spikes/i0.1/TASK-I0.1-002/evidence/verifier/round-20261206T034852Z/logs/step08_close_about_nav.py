# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T034852Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
close=doc.ButtonControl(searchDepth=20, Name='Close')
print('close btn', close.Exists(3,1))
close.Click(simulateMove=False); time.sleep(1)
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
b=nav.ButtonControl(searchDepth=3, Name='Scenario Loader')
b.Click(simulateMove=False); time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
txts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: txts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
print('has 002-01:', 'CLIENT-TASK-I0.1-002-01' in txts, 'ntexts',len(txts))
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'02-loader-page.png')
print('ok')
