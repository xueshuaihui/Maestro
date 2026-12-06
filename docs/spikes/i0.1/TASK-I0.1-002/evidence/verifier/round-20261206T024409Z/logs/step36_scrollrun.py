# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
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

def find_runs():
    runs = []
    def fr(x):
        if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == 'Run': runs.append(x)
        try:
            for ch in x.GetChildren(): fr(ch)
        except Exception: pass
    fr(content)
    return runs

wr = win.BoundingRectangle
cx, cy = wr.left + wr.width()//2, wr.top + wr.height()//2

for sid, idx, shot in [('CLIENT-TASK-I0.1-002-02', 1, '06-scenario02-result.png'),
                       ('CLIENT-TASK-I0.1-002-03', 2, '07-scenario03-result.png')]:
    done = False
    for attempt in range(3):
        runs = find_runs()
        if len(runs) <= idx: print("no run btn"); break
        br = runs[idx].BoundingRectangle
        while br.bottom > wr.bottom - 5 or br.top < wr.top + 5:
            auto.MoveTo(cx, cy, waitTime=0.05); auto.WheelDown(wheelTimes=3, waitTime=0.3)
            time.sleep(0.4)
            runs = find_runs()
            if len(runs) <= idx: break
            br = runs[idx].BoundingRectangle
        b = runs[idx]
        if b.IsOffscreen:
            continue
        pt = b.GetClickablePoint()
        auto.MoveTo(pt[0], pt[1], waitTime=0.15)
        auto.Click(pt[0], pt[1])
        print(sid, "clicked at", pt, "attempt", attempt, flush=True)
        time.sleep(4)
        ts = texts_now()
        i = ts.index(sid) if sid in ts else -1
        seg = ts[i:i+6] if i >= 0 else []
        print(sid, "seg:", seg, flush=True)
        segs = ' '.join(str(seg))
        if 'ADAPTER_UNAVAILABLE' in segs or 'PASS' in segs or 'FAIL' in segs or 'ERROR' in segs:
            img = auto.Bitmap.FromControl(win)
            img.ToFile(ROUND + rf"\screenshots\{shot}")
            print("shot saved:", shot, flush=True)
            done = True
            break
    if not done:
        print(sid, "NOT EXECUTED after retries", flush=True)
