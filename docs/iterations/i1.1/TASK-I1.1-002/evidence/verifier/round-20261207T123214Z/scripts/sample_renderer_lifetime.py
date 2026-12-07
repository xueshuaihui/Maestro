"""Sample the app's WebView2 child processes right after launch to see whether a
renderer is ever created (and whether it dies)."""
from __future__ import annotations

import json
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_common as uc

EXE = r"C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe"


def webview_children(pid: int) -> list[dict]:
    ps = (
        "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
        f"Where-Object {{ $_.ParentProcessId -eq {pid} }} | "
        "ForEach-Object { $t = if ($_.CommandLine -match '--type=([a-z-]+)') { $matches[1] } else { 'browser' }; "
        "\"$($_.ProcessId)|$t\" }"
    )
    out = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout
    rows = []
    for line in out.splitlines():
        line = line.strip()
        if "|" in line:
            p, t = line.split("|", 1)
            rows.append({"pid": p, "type": t})
    return rows


subprocess.run(["powershell", "-NoProfile", "-Command",
                "Get-Process maestro-desktop -ErrorAction SilentlyContinue | Stop-Process -Force"],
               capture_output=True, text=True)
time.sleep(2)

launch = subprocess.run(["powershell", "-NoProfile", "-Command",
                         f"$p = Start-Process -FilePath '{EXE}' -PassThru; $p.Id"],
                        capture_output=True, text=True)
pid_text = launch.stdout.strip().splitlines()[-1] if launch.stdout.strip() else ""
app_pid = int(pid_text) if pid_text.isdigit() else -1

samples = []
started = time.time()
while time.time() - started < 10:
    samples.append({
        "t_ms": round((time.time() - started) * 1000),
        "utc": uc.utc_now(),
        "children": webview_children(app_pid) if app_pid > 0 else [],
    })
    time.sleep(0.5)

record = {"app_pid": app_pid, "samples": samples,
          "renderer_seen": sorted({c["pid"] for s in samples for c in s["children"] if c["type"] == "renderer"}),
          "types_seen": sorted({c["type"] for s in samples for c in s["children"]})}
(uc.LOGS / "renderer-lifetime-sample.json").write_text(json.dumps(record, indent=2), encoding="utf-8")
print(json.dumps({"app_pid": app_pid, "renderer_seen": record["renderer_seen"],
                  "types_seen": record["types_seen"]}, indent=2))
print("first_samples:", json.dumps(samples[:4], indent=1))
