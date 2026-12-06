import sys, time, json, os
import uiautomation as auto
auto.SetGlobalSearchTimeout(5)
TITLE = 'Maestro Spike Harness — TASK-I0.1-009'
ROOT = r'C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-007\docs\spikes\i0.1'
MANIFEST = ROOT + r'\TASK-I0.1-007\client-scenario.yaml'
LOG = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'logs')

def win():
    w = auto.WindowControl(searchDepth=2, Name=TITLE)
    if not w.Exists(5): raise RuntimeError('window not found')
    return w

def dump(name):
    w=win(); w.SetActive()
    lines=[]
    def walk(c,d=0):
        try:
            lines.append('  '*d+f'{c.ControlTypeName}|Name={c.Name}|Class={c.ClassName}|AutoId={c.AutomationId}')
            for ch in c.GetChildren(): walk(ch,d+1)
        except Exception: pass
    walk(w)
    open(os.path.join(LOG,name),'w',encoding='utf-8').write('\n'.join(lines))
    print('dumped',name,len(lines))

def descend(w,typ=None):
    out=[]
    def rec(c):
        for ch in c.GetChildren():
            if typ is None or ch.ControlTypeName==typ: out.append(ch)
            rec(ch)
    rec(w); return out
def buttons(w):
    return descend(w,'ButtonControl')
def find_btn(w,name):
    for c in descend(w,'ButtonControl'):
        if c.Name==name: return c
    raise RuntimeError('button not found: '+name)
def click_name(name):
    w=win(); b=find_btn(w,name); print(name,b.BoundingRectangle); b.Click(); time.sleep(1)
def text_controls(w):
    return descend(w,'TextControl')
def texts():
    w=win(); w.SetActive(); return '\n'.join(c.Name for c in text_controls(w) if c.Name)
def select_scenario(n):
    w=win(); w.SetActive()
    target=f'CLIENT-TASK-I0.1-007-0{n}'
    item=None
    for c in descend(w,'DataItemControl'):
        if c.Name==target: item=c; break
    if item is None: raise RuntimeError('scenario row not found: '+target)
    item.Click(); time.sleep(.5)
    print('selected',target,item.Name)
def run_selected(n):
    select_scenario(n)
    target=f'CLIENT-TASK-I0.1-007-0{n}'
    btn=find_btn(win(),'Run selected')
    print('runbtn',target,btn.BoundingRectangle); btn.Click()
    # poll until Result actual has exit
    last=''
    for i in range(80):
        time.sleep(.5)
        t=texts()
        if 'kind=binary_fingerprint' in t and '| exit=' in t:
            last=t; break
    dump(f'run-{n}-final.txt')
    open(os.path.join(LOG,f'run-{n}-texts.txt'),'w',encoding='utf-8').write(last)
    print('run finished',n,'actual', 'exit=' in last)

def choose_root():
    click_name('Choose spike root…'); time.sleep(1)
    # native file/folder dialog, type into File name edit
    top=auto.GetForegroundControl()
    edits=[c for c in descend(top,'EditControl')]
    print('root dialog edits',[(e.Name,e.BoundingRectangle) for e in edits])
    folder=[e for e in edits if '文件夹' in e.Name]
    if folder: folder[0].Click(); folder[0].SendKeys(ROOT)
    for nm in ['选择文件夹','Select Folder']:
        for b in descend(top,'ButtonControl'):
            if b.Name==nm: print('confirm',nm,b.BoundingRectangle); b.Click(); return
    raise RuntimeError('folder confirm button not found')

def choose_manifest():
    click_name('Choose manifest…'); time.sleep(1)
    top=auto.GetForegroundControl()
    edits=[c for c in descend(top,'EditControl') if c.AutomationId=='1148']
    print('manifest dialog filename edits',[(e.Name,e.BoundingRectangle) for e in edits])
    if edits: edits[0].Click(); edits[0].SendKeys('{Ctrl}a'); edits[0].SendKeys(MANIFEST)
    for b in descend(top,'ButtonControl'):
        if b.Name=='打开(O)': print('open manifest',b.BoundingRectangle); b.Click(); return
    raise RuntimeError('open button not found')

def clear():
    click_name('Clear loaded manifest'); dump('clear-final.txt')

if __name__=='__main__':
    cmd=sys.argv[1]
    if cmd=='dump': dump(sys.argv[2])
    elif cmd=='texts': print(texts())
    elif cmd=='click': click_name(sys.argv[2])
    elif cmd=='root': choose_root()
    elif cmd=='manifest': choose_manifest()
    elif cmd=='select': select_scenario(int(sys.argv[2]))
    elif cmd=='run': run_selected(int(sys.argv[2]))
    elif cmd=='clear': clear()
