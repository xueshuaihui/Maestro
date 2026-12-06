# Recreated verbatim (original temp copy deleted during cleanup).
# Dump controls of the open #32770 dialog.
# -*- coding: utf-8 -*-
import sys, time, ctypes
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
from ctypes import wintypes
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
dlgs=dialogs()
print('dialogs',dlgs)
if not dlgs: sys.exit('no dialog')
dlg=auto.ControlFromHandle(dlgs[0][0])
def walk(d, depth=0):
    if depth>14: return
    try:
        val=''
        try: val=d.GetValuePattern().Value[:120]
        except Exception: pass
        print('  '*depth, d.ControlTypeName, '|Name=', (d.Name or '')[:80], '|Class=', d.ClassName, '|AutoId=', d.AutomationId, '|val=', val)
    except Exception as e:
        print('  '*depth, 'ERR', e)
    try:
        for c in d.GetChildren(): walk(c, depth+1)
    except Exception: pass
walk(dlg)
