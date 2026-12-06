# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
from ctypes import wintypes
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
MANIFEST=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','client-scenario.yaml'])
print('MANIFEST',MANIFEST)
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
btn=doc.ButtonControl(searchDepth=30, Name='Choose manifest…')
print('choose btn',btn.Exists(5,1))
btn.Click(simulateMove=False); time.sleep(3)
dlgs=dialogs(); print('dialogs',dlgs)
if not dlgs: sys.exit('no dialog')
h=dlgs[0][0]; dlg=auto.ControlFromHandle(h); dlg.SetActive(); time.sleep(0.5)
def dump(d,depth=0,maxd=6):
    if depth>maxd:return
    try: print('  '*depth+'['+str(d.ControlTypeName)+'] Name='+repr(d.Name)+' AutoId='+repr(d.AutomationId)+' Class='+repr(d.ClassName))
    except Exception:return
    try:
      for c in d.GetChildren(): dump(c,depth+1,maxd)
    except Exception: pass
dump(dlg)
# find edit
ed=None
pane=dlg.PaneControl(searchDepth=2,ClassName='ComboBoxEx32')
if pane.Exists(2,1): ed=pane.EditControl(searchDepth=3)
if not ed or not ed.Exists(2,1): ed=dlg.EditControl(searchDepth=8,AutomationId='1148')
print('edit',ed.Exists(2,1),ed.BoundingRectangle)
r=ed.BoundingRectangle
auto.Click((r.left+r.right)//2,(r.top+r.bottom)//2); time.sleep(0.8)
auto.SendKeys('{Ctrl}a',interval=0.02,waitTime=0.8)
auto.SendKeys('{Delete}',waitTime=0.5)
auto.SendKeys(MANIFEST,interval=0.02,waitTime=1.0)
val=''
try: val=ed.GetValuePattern().Value
except Exception as e: val='ERR:'+str(e)
print('VALUE',val)
auto.Bitmap.FromControl(dlg).ToFile(ROUND+BS+'screenshots'+BS+'07-manifest-dialog-typed.png')
# click Open
def find_btn(x):
    if x.ControlTypeName=='ButtonControl' and '打开(O)' in (x.Name or ''): return x
    for ch in x.GetChildren():
        rr=find_btn(ch)
        if rr: return rr
b=find_btn(dlg)
print('open btn',b.Exists(2,1),b.Name if b.Exists(1,1) else '')
rb=b.BoundingRectangle
auto.Click((rb.left+rb.right)//2,(rb.top+rb.bottom)//2); time.sleep(3)
print('dialogs after',dialogs())
