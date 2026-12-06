# -*- coding: utf-8 -*-
import subprocess, os, sys
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
LOG=os.path.dirname(os.path.abspath(__file__))
exe=os.path.join('C:',os.sep,'Users','xuesh','.maestro','worktrees','maestro-i0.1-002','docs','spikes','i0.1','TASK-I0.1-002','target','release','ipc-spike.exe')
print('exe exists', os.path.exists(exe), exe)
# variant 1: plain path, empty env
p=subprocess.run([exe,'verify','--scenario','auth-reject'],env={},capture_output=True,timeout=180)
print('V1 plain+env={} exit',p.returncode,'stdout_bytes',len(p.stdout),'stderr',p.stderr[:160])
open(os.path.join(LOG,'manual-run-envempty-v1.stdout'),'wb').write(p.stdout)
open(os.path.join(LOG,'manual-run-envempty-v1.stderr'),'wb').write(p.stderr)
# variant 2: \\?\ verbatim path, empty env
cmd='\\\\?\\'+exe
print('V2 cmd',cmd)
p=subprocess.run([cmd,'verify','--scenario','auth-reject'],env={},capture_output=True,timeout=180)
print('V2 verbatim+env={} exit',p.returncode,'stdout_bytes',len(p.stdout),'stderr',p.stderr[:160])
open(os.path.join(LOG,'manual-run-envempty-v2.stdout'),'wb').write(p.stdout)
open(os.path.join(LOG,'manual-run-envempty-v2.stderr'),'wb').write(p.stderr)
