# -*- coding: utf-8 -*-
import subprocess, os, sys
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
LOG=os.path.dirname(os.path.abspath(__file__))
exe=r'C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-002\docs\spikes\i0.1\TASK-I0.1-002\target\release\ipc-spike.exe'
canon='\\\\?\\'+os.path.realpath(exe)
print('canon',canon)
variants=[
 ('V3 stdin=null+env={}', dict(env={}, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)),
 ('V4 +cwd=taskdir', dict(env={}, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=r'C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-002\docs\spikes\i0.1\TASK-I0.1-002')),
 ('V5 +cwd=D:\WWW\Maestro', dict(env={}, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=r'D:\WWW\Maestro')),
 ('V6 no-env-kw(inherit)', dict(stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)),
]
for name,kw in variants:
    try:
        p=subprocess.run([canon,'verify','--scenario','auth-reject'],timeout=180,**kw)
        print(name,'exit',p.returncode,'stdout first80:',(p.stdout or b'')[:80],'stderr:',(p.stderr or b'')[:100])
        open(os.path.join(LOG,'repro-'+name.split()[0]+'.stdout'),'wb').write(p.stdout or b'')
        open(os.path.join(LOG,'repro-'+name.split()[0]+'.stderr'),'wb').write(p.stderr or b'')
    except Exception as e:
        print(name,'ERR',repr(e))
