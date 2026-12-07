"""Phase A follow-up: the harness is already running (from probe_harness.py).
Sample its WebView2 children over 15s and re-dump the UIA body to see whether a
renderer process is ever created and whether real app UI paints.

Read-only observation; does not relaunch.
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


def find_harness_pid() -> int:
    ps = ("Get-Process maestro-spike-harness -ErrorAction SilentlyContinue | "
          "Sort-Object StartTime | Select-Object -Last 1 -ExpandProperty Id")
    out = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout
    t = out.strip().splitlines()[-1] if out.strip() else ""
    return int(t) if t.isdigit() else -1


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


app_pid = find_harness_pid()
report = {"utc": uc.utc_now(), "app_pid": app_pid}
if app_pid < 0:
    report["error"] = "harness not running"
    print(json.dumps(report))
    raise SystemExit(1)

samples = []
tree_snapshots = []
started = time.time()
while time.time() - started < 15:
    t = round((time.time() - started) * 1000)
    samples.append({"t_ms": t, "children": webview_children(app_pid)})
    if t < 1500 or t % 3000 < 600:
        # dump body texts occasionally
        root = auto.GetRootControl()
        for c in root.GetChildren():
            try:
                if c.ProcessId == app_pid and c.ControlTypeName == "WindowControl":
                    texts = uc.all_texts(c, limit=2000)
                    tree_snapshots.append({"t_ms": t, "text_count": len(texts),
                                           "texts": texts[:100]})
                    break
            except Exception:
                pass
    time.sleep(0.5)

report["renderer_seen"] = sorted({c["pid"] for s in samples for c in s["children"] if c["type"] == "renderer"})
report["types_seen"] = sorted({c["type"] for s in samples for c in s["children"]})
report["samples"] = samples
report["tree_snapshots"] = tree_snapshots

# Final full tree + screenshot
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
    uc.dump_tree(win, uc.LOGS / "harness-tree-final.txt")
    final_texts = uc.all_texts(win, limit=2000)
    report["final_text_count"] = len(final_texts)
    report["final_texts"] = final_texts[:150]
    report["sadtab_present"] = any(("SadTabView" in (x or "")) or ("此页存在问题" in (x or "")) for x in final_texts)
    report["screenshot_final"] = uc.shot(win, "harness-window-final.png")

(uc.LOGS / "probe-harness-long.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
print(json.dumps({
    "app_pid": report["app_pid"],
    "renderer_seen": report["renderer_seen"],
    "types_seen": report["types_seen"],
    "final_text_count": report.get("final_text_count"),
    "sadtab_present": report.get("sadtab_present"),
    "final_texts": report.get("final_texts", [])[:80],
}, ensure_ascii=False, indent=2))
