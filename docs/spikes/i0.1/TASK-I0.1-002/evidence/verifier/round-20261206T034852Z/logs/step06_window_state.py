# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('exists',win.Exists(3,1),'pid',win.ProcessId)
r=win.BoundingRectangle
print('rect',r)
h=win.NativeWindowHandle
user32=ctypes.windll.user32
print('IsWindowVisible',user32.IsWindowVisible(h),'IsIconic',user32.IsIconic(h))
if user32.IsIconic(h):
    user32.ShowWindow(h,9); time.sleep(1)
win.SetActive(); win.SetFocus()
time.sleep(1)
print('rect2',win.BoundingRectangle)
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
b=nav.ButtonControl(searchDepth=3, Name='Scenario Loader')
print('nav exists',b.Exists(3,1),'rect',b.BoundingRectangle if b.Exists(1,1) else None)
r=b.BoundingRectangle
auto.MoveTo((r.left+r.right)//2,(r.top+r.bottom)//2,waitTime=0.2)
auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2)
time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
txts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: txts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
print('has 002-01:', 'CLIENT-TASK-I0.1-002-01' in txts, 'ntexts',len(txts))
