"""Phase B step 1: test the UDF-corruption hypothesis on the unrelated Harness.

Kill the harness (and its WebView2 children) -> rename its user-data folder ->
relaunch -> sample renderers for 15s. If a renderer now appears, the failure was
per-app WebView2 profile corruption (host state), not the product.

Environment attribution only; NOT product evidence.
"""
from __future__ import annotations

import json
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_common as uc
import uiautomation as auto

EXE = r"C:\Users\xuesh\AppData\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe"
UDF = Path(r"C:\Users\xuesh\AppData\Local\com.maestro.spike.i0.1-009\EBWebView")

steps = []


def run_ps(cmd: str) -> str:
    r = subprocess.run(["powershell", "-NoProfile", "-Command", cmd], capture_output=True, text=True)
    return (r.stdout or "") + (r.stderr or "")


# 1) kill harness tree
out = run_ps("Get-Process maestro-spike-harness -ErrorAction SilentlyContinue | Stop-Process -Force; "
             "Start-Sleep -Milliseconds 1500; "
             "(Get-Process maestro-spike-harness -ErrorAction SilentlyContinue | Measure-Object).Count")
steps.append({"action": "kill harness", "result": out.strip()})
time.sleep(1)

# 2) rename UDF
ts = time.strftime("%Y%m%dT%H%M%SZ", time.gmtime())
bak = UDF.parent / f"EBWebView.bak-{ts}"
moved = False
if UDF.exists():
    # ensure no webview2 still holds handles
    run_ps("Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Modules.FileName -match 'com.maestro.spike' } | Stop-Process -Force")
    try:
        UDF.rename(bak)
        moved = True
        steps.append({"action": "rename UDF", "from": str(UDF), "to": str(bak), "ok": True})
    except Exception as exc:
        steps.append({"action": "rename UDF", "ok": False, "error": repr(exc)})
else:
    steps.append({"action": "rename UDF", "note": "UDF did not exist"})

# 3) relaunch
launch = subprocess.run(
    ["powershell", "-NoProfile", "-Command", f"$p = Start-Process -FilePath '{EXE}' -PassThru; $p.Id"],
    capture_output=True, text=True,
)
pid_text = launch.stdout.strip().splitlines()[-1] if launch.stdout.strip() else ""
app_pid = int(pid_text) if pid_text.isdigit() else -1


def webview_children(pid: int) -> list[dict]:
    ps = ("Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
          f"Where-Object {{ $_.ParentProcessId -eq {pid} }} | "
          "ForEach-Object { $t = if ($_.CommandLine -match '--type=([a-z-]+)') { $matches[1] } else { 'browser' }; "
          "\"$($_.ProcessId)|$t\" }")
    o = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout
    rows = []
    for line in o.splitlines():
        line = line.strip()
        if "|" in line:
            p, t = line.split("|", 1)
            rows.append({"pid": p, "type": t})
    return rows


# 4) sample 15s
samples = []
started = time.time()
while time.time() - started < 15:
    samples.append({"t_ms": round((time.time() - started) * 1000),
                    "children": webview_children(app_pid) if app_pid > 0 else []})
    time.sleep(0.5)

report = {
    "utc": uc.utc_now(), "app_pid": app_pid, "udf_moved": moved, "udf_backup": str(bak) if moved else None,
    "steps": steps,
    "renderer_seen": sorted({c["pid"] for s in samples for c in s["children"] if c["type"] == "renderer"}),
    "types_seen": sorted({c["type"] for s in samples for c in s["children"]}),
    "samples": samples,
}

# final tree + texts
root = auto.GetRootControl()
win = None
for c in root.GetChildren():
    try:
        if c.ProcessId == app_pid and c.ControlTypeName == "WindowControl":
            win = c
            break
    except Exception:
        pass
if win is not None:
    uc.dump_tree(win, uc.LOGS / "harness-tree-after-udf-reset.txt")
    texts = uc.all_texts(win, limit=2000)
    report["final_text_count"] = len(texts)
    report["final_texts"] = texts[:120]
    report["sadtab_present"] = any(("SadTabView" in (x or "")) or ("此页存在问题" in (x or "")) for x in texts)
    report["screenshot_final"] = uc.shot(win, "harness-after-udf-reset.png")

(uc.LOGS / "phaseB-step1-harness.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
print(json.dumps({k: v for k, v in report.items() if k not in ("samples",)}, ensure_ascii=False, indent=2))
print("FINAL_TEXTS:", json.dumps(report.get("final_texts", []), ensure_ascii=False)[:2000])
