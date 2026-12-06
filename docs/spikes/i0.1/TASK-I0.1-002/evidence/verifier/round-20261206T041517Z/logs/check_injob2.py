# Recreated verbatim from verifier temp scripts (originals deleted during cleanup).
# -*- coding: utf-8 -*-
import sys, ctypes, os
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
k=ctypes.windll.kernel32
me=os.getpid()
pids=[int(x) for x in sys.argv[1:]]
out=[]
for pid in pids+[me]:
    h=k.OpenProcess(0x1000, False, pid)
    if not h:
        out.append(f'PID {pid}: OpenProcess failed err={k.GetLastError()}'); continue
    b=ctypes.c_bool(False)
    ok=k.IsProcessInJob(h, None, ctypes.byref(b))
    k.CloseHandle(h)
    out.append(f'PID {pid}: IsProcessInJob={bool(b.value)}')
print('; '.join(out))
