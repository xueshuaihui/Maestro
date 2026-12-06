# -*- coding: utf-8 -*-
import sys, json, time, os
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
BS=chr(92)
ROUND=BS.join(['C:','Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','evidence','verifier','round-20261206T031140Z'])
win=auto.WindowControl(searchDepth=1, Name='Maestro Spike Harness — TASK-I0.1-009')
print('WINDOW_EXISTS', win.Exists(5,1))
if not win.Exists(5,1): sys.exit(2)
win.SetActive(); win.SetFocus(); time.sleep(1)
print('HWND',win.NativeWindowHandle,'PID',win.ProcessId,'CLASS',win.ClassName,'RECT',win.BoundingRectangle)
auto.Bitmap.FromControl(win).ToFile(ROUND+BS+'screenshots'+BS+'01-harness-preflight.png')
def dump(x,d=0,maxd=12):
    if d>maxd:return
    try: print('  '*d+'['+str(x.ControlTypeName)+'] Name='+repr(x.Name)+' AutoId='+repr(x.AutomationId)+' Class='+repr(x.ClassName))
    except Exception:return
    try:
      for c in x.GetChildren(): dump(c,d+1,maxd)
    except Exception: pass
dump(win)
