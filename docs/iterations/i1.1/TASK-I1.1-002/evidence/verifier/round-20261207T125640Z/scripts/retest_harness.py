"""Re-test the Harness after Phase B repairs: relaunch and sample renderer 12s."""
from __future__ import annotations
import json, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_common as uc
import uiautomation as auto

EXE = r"C:\Users\xuesh\AppData\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe"
subprocess.run(["powershell","-NoProfile","-Command","Get-Process maestro-spike-harness -ErrorAction SilentlyContinue | Stop-Process -Force"],capture_output=True,text=True)
time.sleep(1.5)
launch = subprocess.run(["powershell","-NoProfile","-Command",f"$p = Start-Process -FilePath '{EXE}' -PassThru; $p.Id"],capture_output=True,text=True)
pt = launch.stdout.strip().splitlines()[-1] if launch.stdout.strip() else ""
pid = int(pt) if pt.isdigit() else -1

def children(p):
    ps=("Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
        f"Where-Object {{ $_.ParentProcessId -eq {p} }} | "
        "ForEach-Object { $t = if ($_.CommandLine -match '--type=([a-z-]+)') { $matches[1] } else { 'browser' }; \"$($_.ProcessId)|$t\" }")
    o=subprocess.run(["powershell","-NoProfile","-Command",ps],capture_output=True,text=True).stdout
    r=[]
    for line in o.splitlines():
        line=line.strip()
        if "|" in line:
            a,b=line.split("|",1); r.append({"pid":a,"type":b})
    return r

samples=[]; started=time.time()
while time.time()-started<12:
    samples.append({"t_ms":round((time.time()-started)*1000),"children":children(pid) if pid>0 else []})
    time.sleep(0.5)
rep={"utc":uc.utc_now(),"app_pid":pid,
     "renderer_seen":sorted({c["pid"] for s in samples for c in s["children"] if c["type"]=="renderer"}),
     "types_seen":sorted({c["type"] for s in samples for c in s["children"]})}
root=auto.GetRootControl(); win=None
for c in root.GetChildren():
    try:
        if c.ProcessId==pid and c.ControlTypeName=="WindowControl": win=c; break
    except Exception: pass
if win is not None:
    texts=uc.all_texts(win,limit=2000)
    rep["text_count"]=len(texts); rep["texts"]=texts[:60]
(uc.LOGS/"phaseB-retest-harness.json").write_text(json.dumps(rep,ensure_ascii=False,indent=2),encoding="utf-8")
print(json.dumps(rep,ensure_ascii=False,indent=2))
