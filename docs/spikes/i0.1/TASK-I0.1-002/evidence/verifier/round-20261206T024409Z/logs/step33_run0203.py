# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')

# screenshot current (01 result)
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\05-scenario01-result-adapter-unavailable.png")

def find_runs(x, out):
    if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == 'Run':
        out.append(x)
    for ch in x.GetChildren(): find_runs(x := x, out) if False else None
def find_runs2(x, out):
    if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == 'Run':
        out.append(x)
    try:
        for ch in x.GetChildren(): find_runs2(ch, out)
    except Exception: pass
runs = []
find_runs2(content, runs)
print("runs:", len(runs))

# run 02
r = runs[1].BoundingRectangle
auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
print("clicked run 02"); time.sleep(4)
texts = []
def grab(d):
    if d.ControlTypeName == 'TextControl' and d.Name: texts.append(d.Name)
    for ch in d.GetChildren(): grab(ch)
grab(content)
idx = [i for i,t in enumerate(texts) if t == 'CLIENT-TASK-I0.1-002-02']
for t in texts[idx[0]:idx[0]+20] if idx else []:
    print("02|", t[:300])
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\06-scenario02-result.png")

# run 03
runs = []
find_runs2(content, runs)
r = runs[2].BoundingRectangle
auto.Click((r.left+r.right)//2, (r.top+r.bottom)//2)
print("clicked run 03"); time.sleep(4)
texts = []
grab(content)
idx = [i for i,t in enumerate(texts) if t == 'CLIENT-TASK-I0.1-002-03']
for t in texts[idx[0]:idx[0]+20] if idx else []:
    print("03|", t[:300])
img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\07-scenario03-result.png")
