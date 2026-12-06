# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
b=nav.ButtonControl(searchDepth=3, Name='Scenario Loader')
print('nav exists', b.Exists(3,1))
b.Click(simulateMove=False)
time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
txts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: txts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
print('first texts:', [t[:40] for t in txts[:4]])
print('has 002-01:', 'CLIENT-TASK-I0.1-002-01' in txts)
