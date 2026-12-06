# Recreated verbatim (original temp copy deleted during cleanup).
# Minimal: click Run for one scenario row, then exit immediately.
# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
SC='CLIENT-TASK-I0.1-003-0'+sys.argv[1]
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
content=doc.GroupControl(searchDepth=6,ClassName='content')
def find_run(sc):
    seq=[]
    def walk(d):
        if d.ControlTypeName=='TextControl' and d.Name==sc: seq.append('T')
        elif d.ControlTypeName=='ButtonControl' and d.Name=='Run': seq.append(('B',d))
        try:
            for c in d.GetChildren(): walk(c)
        except Exception: pass
    walk(content)
    for i,e in enumerate(seq):
        if e=='T':
            for e2 in seq[i:]:
                if isinstance(e2,tuple): return e2[1]
    return None
btn=find_run(SC)
print('run btn found', btn is not None, btn.BoundingRectangle if btn else None)
btn.Click(simulateMove=False)
print('clicked', time.strftime('%H:%M:%S'))
