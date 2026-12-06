# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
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

ts = texts_now()
# find all 'Result' sections and actual values
for sid in ['CLIENT-TASK-I0.1-002-01','CLIENT-TASK-I0.1-002-02','CLIENT-TASK-I0.1-002-03']:
    # print the segment between 'Result' and 'Evidence bundle'
    try:
        i_res = len(ts) - 1 - ts[::-1].index('Result')
    except ValueError:
        continue
    print("=== last Result section ===")
    for t in ts[i_res:i_res+18]:
        print("R|", t[:400])

img = auto.Bitmap.FromControl(win)
img.ToFile(ROUND + r"\screenshots\06-scenario0203-all-adapter-unavailable.png")
print("saved full shot")

# also capture Diagnostics and Platform pages for record
nav = doc.GroupControl(searchDepth=6, ClassName='nav-rail')
def btn(name):
    def f(x):
        if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == name: return x
        for ch in x.GetChildren():
            r = f(ch)
            if r: return r
    return f(nav)
b = btn('Diagnostics')
if b and b.Exists(2,1):
    pt = b.GetClickablePoint(); auto.Click(pt[0], pt[1]); time.sleep(1.5)
    img = auto.Bitmap.FromControl(win)
    img.ToFile(ROUND + r"\screenshots\08-diagnostics-page.png")
    print("diag shot saved")
b = btn('Platform & Limitations')
if b and b.Exists(2,1):
    pt = b.GetClickablePoint(); auto.Click(pt[0], pt[1]); time.sleep(1.5)
    img = auto.Bitmap.FromControl(win)
    img.ToFile(ROUND + r"\screenshots\09-platform-page.png")
    print("platform shot saved")
