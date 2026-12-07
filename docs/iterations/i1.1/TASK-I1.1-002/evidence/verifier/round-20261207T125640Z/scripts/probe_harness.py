"""Phase A step 1: launch the I0.1-009 Spike Harness (a real, unrelated Tauri app
on this same host) and inspect its window under UIA. If the harness renders its
real UI, the host WebView2 runtime works and the I1.1-002 failure is product-side.

This is host-health attribution only; it is NOT product evidence.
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


# Kill any stale harness first.
subprocess.run(["powershell", "-NoProfile", "-Command",
                "Get-Process maestro-spike-harness -ErrorAction SilentlyContinue | Stop-Process -Force"],
               capture_output=True, text=True)
time.sleep(1)

launch = subprocess.run(
    ["powershell", "-NoProfile", "-Command",
     f"$p = Start-Process -FilePath '{EXE}' -PassThru; $p.Id"],
    capture_output=True, text=True,
)
pid_text = launch.stdout.strip().splitlines()[-1] if launch.stdout.strip() else ""
app_pid = int(pid_text) if pid_text.isdigit() else -1

report = {"utc_launch": uc.utc_now(), "exe": EXE, "app_pid": app_pid,
          "launch_stdout": launch.stdout, "launch_stderr": launch.stderr}

# Poll for a top-level window owned by this PID for up to 60s, sampling renderers.
samples = []
win = None
started = time.time()
while time.time() - started < 60:
    samples.append({
        "t_ms": round((time.time() - started) * 1000),
        "children": webview_children(app_pid) if app_pid > 0 else [],
    })
    if win is None and app_pid > 0:
        root = auto.GetRootControl()
        for c in root.GetChildren():
            try:
                if c.ProcessId == app_pid and c.ControlTypeName == "WindowControl":
                    win = c
                    break
            except Exception:
                pass
    if win is not None:
        # give it a couple seconds to paint before we stop
        time.sleep(2)
        break
    time.sleep(0.5)

report["window_found"] = win is not None
report["renderer_seen"] = sorted({c["pid"] for s in samples for c in s["children"] if c["type"] == "renderer"})
report["types_seen"] = sorted({c["type"] for s in samples for c in s["children"]})
report["sample_count"] = len(samples)

if win is not None:
    try:
        report["window_name"] = win.Name
        report["window_class"] = win.ClassName
        report["handle"] = win.NativeWindowHandle
        report["rect"] = str(win.BoundingRectangle)
    except Exception as exc:
        report["window_meta_error"] = repr(exc)
    uc.dump_tree(win, uc.LOGS / "harness-tree.txt")
    texts = uc.all_texts(win, limit=2000)
    report["text_count"] = len(texts)
    report["texts_sample"] = texts[:120]
    # Look for the expected real harness landmarks.
    for needle in ("Scenario Loader", "Diagnostics", "Fixture", "Run", "Load"):
        report[f"has:{needle}"] = any(needle.lower() in (t or "").lower() for t in texts)
    shot_info = uc.shot(win, "harness-window.png")
    report["screenshot"] = shot_info
    report["sadtab_present"] = any("SadTabView" in (t or "") or "此页存在问题" in (t or "") for t in texts)

(uc.LOGS / "probe-harness.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
print(json.dumps({k: v for k, v in report.items() if k not in ("texts_sample", "launch_stdout")},
                 ensure_ascii=False, indent=2))
print("TEXTS_SAMPLE:", json.dumps(report.get("texts_sample", []), ensure_ascii=False)[:3000])
