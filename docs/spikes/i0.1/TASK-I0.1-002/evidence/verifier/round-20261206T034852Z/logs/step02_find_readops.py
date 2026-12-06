# -*- coding: utf-8 -*-
import sys, time
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T034852Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
btns=[]
def gb(d):
    if d.ControlTypeName=='ButtonControl': btns.append(str(d.Name))
    try:
      for c in d.GetChildren(): gb(c)
    except Exception: pass
gb(nav)
print('NAV BUTTONS:', btns)
# dump each page's text quickly, looking for read_text_file/operation entries
for name in btns:
    if name in ('Scenario Loader','Scenario Loader'): pass
    b=nav.ButtonControl(searchDepth=3, Name=name)
    if not b.Exists(2,1): continue
    b.Click(simulateMove=False); time.sleep(1.5)
    content=doc.GroupControl(searchDepth=6,ClassName='content')
    texts=[]
    def grab(d):
        if d.ControlTypeName=='TextControl' and d.Name: texts.append(d.Name)
        if d.ControlTypeName=='ButtonControl': texts.append('BTN:'+str(d.Name))
        try:
            for c in d.GetChildren(): grab(c)
        except Exception: pass
    grab(content)
    hits=[t for t in texts if ('auth-matrix' in t or 'latency-matrix' in t or 'read_text' in t or 'operation' in t.lower() or 'Operation' in t)]
    print('=== PAGE', name, 'texts', len(texts))
    for h in hits[:20]: print('   H|',h[:200])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'02-nav-pages.png')
