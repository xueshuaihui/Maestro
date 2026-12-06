# -*- coding: utf-8 -*-
import sys, time, glob, os, shutil
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T034852Z'])
RUNS=BS.join(['C:','Users','xuesh','AppData','Roaming','com.maestro.spike.i0.1-009','runs'])
SC='CLIENT-TASK-I0.1-002-0'+sys.argv[1]   # 1,2,3
SHOT=sys.argv[2]

win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
nav.ButtonControl(searchDepth=3, Name='Scenario Loader').Click(simulateMove=False); time.sleep(1.5)
content=doc.GroupControl(searchDepth=6,ClassName='content')

def texts():
    out=[]
    def grab(d):
        if d.ControlTypeName=='TextControl' and d.Name: out.append(d.Name)
        try:
            for c in d.GetChildren(): grab(c)
        except Exception: pass
    grab(content)
    return out

# locate the row containing SC id, then the Run button after it (DFS order)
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

before=set(glob.glob(RUNS+BS+'run-*.json'))
btn=find_run(SC)
print('run btn found', btn is not None, btn.BoundingRectangle if btn else None)
btn.Click(simulateMove=False)
print('clicked', time.strftime('%H:%M:%S'))
# poll for terminal status
final=None
for i in range(60):
    time.sleep(3)
    ts=texts()
    try:
        j=ts.index(SC)
        st=ts[j+3]
        if st in ('SUCCESS','FAIL','ERROR','NEEDS_HUMAN','HARNESS_OBSERVED'):
            final=st; break
    except Exception: pass
print('final status', final, 'after', (i+1)*3, 's')
ts=texts()
started=False
for t in ts:
    if t==SC: started=True
    if started: print('T|',t[:2000])
new=set(glob.glob(RUNS+BS+'run-*.json'))-before
for f in new:
    dst=ROUND+BS+'logs'+BS+os.path.basename(f).replace('run-','run-sc'+sys.argv[1]+'-')
    shutil.copyfile(f,dst); print('copied',dst)
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+SHOT)
print('shot ok')
