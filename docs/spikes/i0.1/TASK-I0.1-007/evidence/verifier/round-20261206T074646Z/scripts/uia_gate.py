# -*- coding: utf-8 -*-
"""Round-2 verifier UIA driver for TASK-I0.1-007 (reused from round-20261206T073514Z
uia_gate.py, with screenshot channel switched to uiautomation.Bitmap.FromControl
(ctypes GDI, no PowerShell Add-Type), per the 003 PASS-round precedent)."""
import sys, time, json, os, glob, shutil
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
import uiautomation as auto
auto.SetGlobalSearchTimeout(5)
TITLE = 'Maestro Spike Harness — TASK-I0.1-009'
BS = chr(92)
ROOT = BS.join(['C:', 'Users', 'xuesh', '.maestro', 'worktrees', 'maestro-i0.1-007', 'docs', 'spikes', 'i0.1'])
MANIFEST = ROOT + BS + 'TASK-I0.1-007' + BS + 'client-scenario.yaml'
ROUND = BS.join(['C:', 'Users', 'xuesh', '.maestro', 'worktrees', 'maestro-i0.1-007', 'docs', 'spikes', 'i0.1',
                 'TASK-I0.1-007', 'evidence', 'verifier', 'round-20261206T074646Z'])
LOG = os.path.join(ROUND, 'logs')
SHOTDIR = os.path.join(ROUND, 'screenshots')
RUNS = BS.join(['C:', 'Users', 'xuesh', 'AppData', 'Roaming', 'com.maestro.spike.i0.1-009', 'runs'])

def win():
    w = auto.WindowControl(searchDepth=2, Name=TITLE)
    if not w.Exists(10): raise RuntimeError('window not found')
    return w

def dump(name):
    w = win(); w.SetActive()
    lines = []
    def walk(c, d=0):
        try:
            lines.append('  '*d + f'{c.ControlTypeName}|Name={c.Name}|Class={c.ClassName}|AutoId={c.AutomationId}')
            for ch in c.GetChildren(): walk(ch, d+1)
        except Exception: pass
    walk(w)
    open(os.path.join(LOG, name), 'w', encoding='utf-8').write('\n'.join(lines))
    print('dumped', name, len(lines))

def descend(w, typ=None):
    out = []
    def rec(c):
        for ch in c.GetChildren():
            if typ is None or ch.ControlTypeName == typ: out.append(ch)
            rec(ch)
    rec(w); return out

def find_btn(w, name):
    for c in descend(w, 'ButtonControl'):
        if c.Name == name: return c
    raise RuntimeError('button not found: ' + name)

def click_name(name):
    w = win(); b = find_btn(w, name); print(name, b.BoundingRectangle); b.Click(); time.sleep(1)

def texts():
    w = win(); w.SetActive()
    return '\n'.join(c.Name for c in descend(w, 'TextControl') if c.Name)

def shot(name):
    w = win(); w.SetActive(); w.SetFocus()
    p = os.path.join(SHOTDIR, name)
    auto.Bitmap.FromControl(w).ToFile(p)
    sz = os.path.getsize(p)
    open(p + '.b64', 'wb').write(__import__('base64').b64encode(open(p, 'rb').read()))
    os.remove(p)
    print('shot ok', name, 'bytes', sz)

def maximize():
    w = win()
    try:
        w.ShowWindow(auto.ShowWindowCommand.Maximize)
        print('maximized via ShowWindow')
    except Exception as e:
        print('ShowWindow failed', e)
        for b in descend(w, 'ButtonControl'):
            if b.Name in ('最大化', 'Maximize'):
                b.Click(); print('maximized via button'); break
    time.sleep(1)

def select_scenario(n):
    w = win(); w.SetActive()
    target = f'CLIENT-TASK-I0.1-007-0{n}'
    item = None
    for c in descend(w, 'DataItemControl'):
        if c.Name == target: item = c; break
    if item is None: raise RuntimeError('scenario row not found: ' + target)
    item.Click(); time.sleep(.5)
    print('selected', target, item.Name)

def run_selected(n):
    select_scenario(n)
    target = f'CLIENT-TASK-I0.1-007-0{n}'
    before = set(glob.glob(RUNS + BS + 'run-*.json'))
    btn = find_btn(win(), 'Run selected')
    print('runbtn', target, btn.BoundingRectangle); btn.Click()
    last = ''
    for i in range(100):
        time.sleep(.5)
        t = texts()
        if 'kind=binary_fingerprint' in t and '| exit=' in t:
            last = t; break
    dump(f'run-{n}-final.txt')
    open(os.path.join(LOG, f'run-{n}-texts.txt'), 'w', encoding='utf-8').write(last)
    new = set(glob.glob(RUNS + BS + 'run-*.json')) - before
    for f in sorted(new):
        dst = os.path.join(LOG, os.path.basename(f).replace('run-', f'run-sc{n}-'))
        shutil.copyfile(f, dst); print('copied', dst)
    print('run finished', n, 'exit_observed=', '| exit=' in last, 'new_runs=', len(new))
    shot(f'0{4+n}-run-sc{n}.png')

def choose_root():
    click_name('Choose spike root…'); time.sleep(1)
    top = auto.GetForegroundControl()
    edits = [c for c in descend(top, 'EditControl')]
    print('root dialog edits', [(e.Name, e.BoundingRectangle) for e in edits])
    folder = [e for e in edits if '文件夹' in e.Name]
    if folder:
        folder[0].Click()
        folder[0].SendKeys('{Ctrl}a'); folder[0].SendKeys(ROOT)
    for nm in ['选择文件夹', 'Select Folder']:
        for b in descend(top, 'ButtonControl'):
            if b.Name == nm:
                print('confirm', nm, b.BoundingRectangle); b.Click(); return
    raise RuntimeError('folder confirm button not found')

def choose_manifest():
    click_name('Choose manifest…'); time.sleep(1)
    top = auto.GetForegroundControl()
    edits = [c for c in descend(top, 'EditControl') if c.AutomationId == '1148']
    print('manifest dialog filename edits', [(e.Name, e.BoundingRectangle) for e in edits])
    if edits:
        edits[0].Click(); edits[0].SendKeys('{Ctrl}a'); edits[0].SendKeys(MANIFEST)
    for b in descend(top, 'ButtonControl'):
        if b.Name == '打开(O)':
            print('open manifest', b.BoundingRectangle); b.Click(); return
    raise RuntimeError('open button not found')

def clear():
    click_name('Clear loaded manifest'); dump('clear-final.txt')

if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'dump': dump(sys.argv[2])
    elif cmd == 'texts': print(texts())
    elif cmd == 'shot': shot(sys.argv[2])
    elif cmd == 'maximize': maximize()
    elif cmd == 'click': click_name(sys.argv[2])
    elif cmd == 'root': choose_root()
    elif cmd == 'manifest': choose_manifest()
    elif cmd == 'run': run_selected(int(sys.argv[2]))
    elif cmd == 'clear': clear()
