# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
from ctypes import wintypes
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T034852Z'])
MANIFEST=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','client-scenario.yaml'])
user32=ctypes.windll.user32
def dialogs():
    res=[]
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def cb(h,lp):
        cls=ctypes.create_unicode_buffer(256); user32.GetClassNameW(h,cls,256)
        buf=ctypes.create_unicode_buffer(512); user32.GetWindowTextW(h,buf,512)
        if cls.value=='#32770' and user32.IsWindowVisible(h): res.append((h,buf.value))
        return True
    user32.EnumWindows(cb,0)
    return res
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
win.SetActive(); win.SetFocus()
doc=win.PaneControl(searchDepth=1,ClassName='WRY_WEBVIEW').DocumentControl(searchDepth=15,AutomationId='RootWebArea')
nav=doc.GroupControl(searchDepth=6,ClassName='nav-rail')
nav.ButtonControl(searchDepth=3, Name='Scenario Loader').Click(simulateMove=False); time.sleep(2)
content=doc.GroupControl(searchDepth=6,ClassName='content')
txts=[]
def grab(d):
    if d.ControlTypeName=='TextControl' and d.Name: txts.append(d.Name)
    try:
        for c in d.GetChildren(): grab(c)
    except Exception: pass
grab(content)
for t in txts:
    if 'Spike root' in t or 'i0.1' in t or 'registered' in t or 'rejected' in t or 'resolution source' in t:
        print('PRE|',t[:220])
# load manifest
btn=doc.ButtonControl(searchDepth=30, Name='Choose manifest…')
print('choose btn',btn.Exists(5,1))
btn.Click(simulateMove=False); time.sleep(3)
dlgs=dialogs(); print('dialogs',dlgs)
if not dlgs: sys.exit('no dialog')
h=dlgs[0][0]; dlg=auto.ControlFromHandle(h); dlg.SetActive(); time.sleep(0.5)
ed=None
pane=dlg.PaneControl(searchDepth=2,ClassName='ComboBoxEx32')
if pane.Exists(2,1): ed=pane.EditControl(searchDepth=3)
if not ed or not ed.Exists(2,1): ed=dlg.EditControl(searchDepth=8,AutomationId='1148')
r=ed.BoundingRectangle
auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2); time.sleep(0.8)
auto.SendKeys('{Ctrl}a',interval=0.02,waitTime=0.8)
auto.SendKeys('{Delete}',waitTime=0.5)
auto.SendKeys(MANIFEST,interval=0.02,waitTime=1.0)
try: val=ed.GetValuePattern().Value
except Exception as e: val='ERR:'+str(e)
print('VALUE',val)
def find_btn(x):
    if x.ControlTypeName=='ButtonControl' and '打开(O)' in (x.Name or ''): return x
    for ch in x.GetChildren():
        rr=find_btn(ch)
        if rr: return rr
b=find_btn(dlg)
rb=b.BoundingRectangle
auto.Click((rb.left+rb.right)//2,(rb.top+rb.bottom)//2); time.sleep(3)
print('dialogs after',dialogs())
txts=[]
def grab2(d):
    if d.ControlTypeName=='TextControl' and d.Name: txts.append(d.Name)
    try:
        for c in d.GetChildren(): grab2(c)
    except Exception: pass
grab2(content)
for t in txts:
    if 'loaded' in t or 'registered' in t or 'rejected' in t or t.startswith('CLIENT-TASK') or 'AC-0' in t:
        print('POST|',t[:200])
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'08-relaunch-manifest-loaded.png')
