# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')
texts = []
def grab(d):
    if d.ControlTypeName == 'TextControl' and d.Name: texts.append(d.Name)
    for ch in d.GetChildren(): grab(ch)
grab(content)
# print everything from the table row status onward
started = False
for t in texts:
    if t == 'CLIENT-TASK-I0.1-002-01': started = True
    if started: print("T:", t[:500])
