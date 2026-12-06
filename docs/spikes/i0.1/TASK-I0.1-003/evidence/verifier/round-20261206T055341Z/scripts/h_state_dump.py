# Recreated verbatim (original temp copy deleted during cleanup).
# Dump harness window state via UIA after explorer.exe launch; screenshot.
# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-003','docs','spikes','i0.1','TASK-I0.1-003','evidence','verifier','round-20261206T055341Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
ok=win.Exists(15,1)
print('window exists', ok)
if not ok:
    sys.exit('no window')
win.SetActive(); win.SetFocus()
time.sleep(1)
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
print('doc exists', doc.Exists(10,1))
content=doc.GroupControl(searchDepth=6,ClassName='content')
texts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: texts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
print('text count', len(texts))
for t in texts[:30]: print('T|', t[:300])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'01-explorer-launch.png')
print('shot ok')
