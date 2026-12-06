# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8')
import uiautomation as auto

ROUND = r"d:/WWW/Maestro/docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/round-20261206T024409Z"
win = auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc = win.PaneControl(searchDepth=1, ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15, AutomationId='RootWebArea')
content = doc.GroupControl(searchDepth=6, ClassName='content')

def row_status(content, sid):
    texts = []
    def grab(d):
        if d.ControlTypeName == 'TextControl' and d.Name: texts.append(d.Name)
        for ch in d.GetChildren(): grab(ch)
    grab(content)
    idx = [i for i,t in enumerate(texts) if t == sid]
    if not idx: return None
    seg = texts[idx[0]:idx[0]+5]
    return seg

def find_runs(content):
    runs = []
    def fr(x):
        if x.ControlTypeName == 'ButtonControl' and (x.Name or '') == 'Run': runs.append(x)
        try:
            for ch in x.GetChildren(): fr(ch)
        except Exception: pass
    fr(content)
    return runs

wr = win.BoundingRectangle
print("win rect:", wr)

for sid, run_idx, shot in [('CLIENT-TASK-I0.1-002-02', 1, '06-scenario02-result.png'),
                            ('CLIENT-TASK-I0.1-002-03', 2, '07-scenario03-result.png')]:
    for attempt in range(3):
        runs = find_runs(content)
        if len(runs) <= run_idx:
            print(sid, "no run btn", len(runs)); break
        b = runs[run_idx]
        br = b.BoundingRectangle
        print(sid, "attempt", attempt, "rect:", br)
        # scroll into view via pattern
        try:
            sp = b.GetScrollItemPattern() if hasattr(b, 'GetScrollItemPattern') else None
            if sp: sp.ScrollIntoView(); time.sleep(0.5)
        except Exception as e:
            print("scroll fail:", e)
        br = b.BoundingRectangle
        if br.top > wr.bottom-10 or br.bottom < wr.top:
            print("offscreen, scrolling page"); auto.WheelDown(wr.left+wr.width()//2, (wr.top+wr.bottom)//2, 3)
            time.sleep(0.5)
            br = b.BoundingRectangle
        pt = b.GetClickablePoint()
        auto.MoveTo(pt[0], pt[1], waitTime=0.1)
        auto.Click(pt[0], pt[1])
        time.sleep(4)
        st = row_status(content, sid)
        print(sid, "status seg:", st)
        if st and ('ADAPTER_UNAVAILABLE' in str(st) or 'PASS' in str(st) or 'FAIL' in str(st) or 'ERROR' in str(st)):
            img = auto.Bitmap.FromControl(win)
            img.ToFile(ROUND + rf"\screenshots\{shot}")
            print("shot saved:", shot)
            break
    else:
        print(sid, "still not run after retries")
