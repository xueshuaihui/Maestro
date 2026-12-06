# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
nav = doc.GroupControl(searchDepth=6, ClassName='nav-rail')
b = nav.ButtonControl(searchDepth=3, Name='Scenario Loader')
b.Click(simulateMove=False); time.sleep(1.5)
content = doc.GroupControl(searchDepth=6, ClassName='content')

def texts_now():
    texts = []
    def grab(d):
        if d.ControlTypeName == 'TextControl' and d.Name: texts.append(d.Name)
        try:
            for ch in d.GetChildren(): grab(ch)
        except Exception: pass
    grab(content)
    return texts

def find_text_rect(sid):
    res = []
    def f(x):
        if x.ControlTypeName == 'TextControl' and (x.Name or '') == sid: res.append(x)
        try:
            for ch in x.GetChildren(): f(ch)
        except Exception: pass
    f(content)
    return res[0].BoundingRectangle if res else None

wr = win.BoundingRectangle
cx, cy = wr.left + wr.width()//2, wr.top + wr.height()//2

def shot(name):
    img = auto.Bitmap.FromControl(win)
    img.ToFile(ROUND + rf"\screenshots\{name}")
    print("saved", name)

# scroll down until row 02 visible
for _ in range(15):
    r = find_text_rect('CLIENT-TASK-I0.1-002-02')
    if r and r.top < wr.bottom-30 and r.bottom > wr.top+30:
        break
    auto.MoveTo(cx, cy, waitTime=0.05); auto.WheelDown(wheelTimes=3, waitTime=0.3)
else:
    pass
r = find_text_rect('CLIENT-TASK-I0.1-002-02')
print("row02 rect:", r)
shot('06-scenario02-result.png')
# scroll more until row 03 visible well
for _ in range(15):
    r3 = find_text_rect('CLIENT-TASK-I0.1-002-03')
    if r3 and r3.top > wr.top+100:
        break
    auto.MoveTo(cx, cy, waitTime=0.05); auto.WheelDown(wheelTimes=3, waitTime=0.3)
r3 = find_text_rect('CLIENT-TASK-I0.1-002-03')
print("row03 rect:", r3)
shot('07-scenario03-result.png')

# also verify status text right after each row id in reading order
ts = texts_now()
for sid in ['CLIENT-TASK-I0.1-002-01','CLIENT-TASK-I0.1-002-02','CLIENT-TASK-I0.1-002-03']:
    if sid in ts:
        i = ts.index(sid)
        print(sid, "->", ts[i+3])
