"""Diagnostic: relaunch the Harness with WebView2 verbose logging enabled via
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, then read the browser debug.log to learn
WHY the renderer process is never created.

Environment attribution only; NOT product evidence.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_common as uc

EXE = r"C:\Users\xuesh\AppData\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe"
UDF = Path(r"C:\Users\xuesh\AppData\Local\com.maestro.spike.i0.1-009\EBWebView")

# Kill current harness
subprocess.run(["powershell", "-NoProfile", "-Command",
                "Get-Process maestro-spike-harness -ErrorAction SilentlyContinue | Stop-Process -Force"],
               capture_output=True, text=True)
time.sleep(1.5)
# ensure webview children of harness gone
subprocess.run(["powershell", "-NoProfile", "-Command",
                "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
                "Where-Object { $_.CommandLine -match 'com.maestro.spike' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }"],
               capture_output=True, text=True)
time.sleep(1)

env = dict(os.environ)
env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = "--enable-logging --v=1"
# Launch via PowerShell but pass the env; Start-Process inherits process env.
ps = (
    f"$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--enable-logging --v=1'; "
    f"$p = Start-Process -FilePath '{EXE}' -PassThru; $p.Id"
)
launch = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True)
pid_text = launch.stdout.strip().splitlines()[-1] if launch.stdout.strip() else ""
app_pid = int(pid_text) if pid_text.isdigit() else -1

report = {"utc": uc.utc_now(), "app_pid": app_pid,
          "additional_args": env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"],
          "launch_stdout": launch.stdout, "launch_stderr": launch.stderr}

time.sleep(10)

# collect debug.log lines mentioning renderer
log_candidates = list(UDF.glob("debug.log")) + list((UDF / "Default").glob("debug.log"))
logs = {}
for lp in log_candidates:
    try:
        text = lp.read_text(encoding="utf-8", errors="replace")
    except Exception as exc:
        text = f"<read error {exc!r}>"
    logs[str(lp)] = text

report["log_files"] = list(logs.keys())
# Extract renderer-relevant lines
interesting = []
for path, text in logs.items():
    for line in text.splitlines():
        low = line.lower()
        if any(k in low for k in ("renderer", "error", "fail", "sandbox", "spawn", "crash", "cannot", "denied", "access", "launch")):
            interesting.append(line)
report["interesting_lines"] = interesting[-150:]
report["log_sizes"] = {p: len(t) for p, t in logs.items()}

# dump full logs to evidence
for path, text in logs.items():
    fn = "webview2-" + Path(path).parent.name + "-debug.log"
    (uc.LOGS / fn).write_text(text, encoding="utf-8", errors="replace")

(uc.LOGS / "phaseB-diag-webview2-logging.json").write_text(
    json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
print(json.dumps({k: v for k, v in report.items() if k != "interesting_lines"}, ensure_ascii=False, indent=2))
print("=== INTERESTING LINES ===")
print("\n".join(report["interesting_lines"][-80:]))
