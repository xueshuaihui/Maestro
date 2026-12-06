# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')
print("content ok", flush=True)

def texts_now():
    texts = []
    def grab(d):
        if d.ControlTypeName == 'TextControl' and d.Name: texts.append(d.Name)
        try:
            for ch in d.GetChildren(): grab(ch)
        except Exception: pass
    grab(content)
    return texts

def find_runs():
    runs = []
    def fr(x):
        if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == 'Run': runs.append(x)
        try:
            for ch in x.GetChildren(): fr(ch)
        except Exception: pass
    fr(content)
    return runs

# check rects of run buttons now
for i, b in enumerate(find_runs()):
    print(i, b.BoundingRectangle, b.IsOffscreen if hasattr(b,'IsOffscreen') else '?', flush=True)
