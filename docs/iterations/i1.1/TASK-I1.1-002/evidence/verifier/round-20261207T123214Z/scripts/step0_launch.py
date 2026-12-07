"""Step 0: confirm the real installed window exists, capture identity and initial tree."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_common as uc

win = uc.wait_window(90.0)
report = {"found": win is not None, "wait_finished_utc": uc.utc_now()}
if win is None:
    print(json.dumps(report, ensure_ascii=False))
    raise SystemExit(1)

report.update(
    {
        "name": win.Name,
        "class": win.ClassName,
        "handle": win.NativeWindowHandle,
        "process_id": win.ProcessId,
        "rect": str(win.BoundingRectangle),
        "control_type": win.ControlTypeName,
    }
)

# Process identity from the OS, not from the UI.
ps = subprocess.run(
    [
        "powershell",
        "-NoProfile",
        "-Command",
        f"Get-CimInstance Win32_Process -Filter \"ProcessId={win.ProcessId}\" | "
        "Select-Object ProcessId,Name,ExecutablePath,CommandLine | Format-List",
    ],
    capture_output=True,
    text=True,
)
(uc.LOGS / "process-snapshot-launch.txt").write_text(ps.stdout, encoding="utf-8")
report["process_snapshot"] = ps.stdout.strip()

tree_path = uc.LOGS / "tree-00-launch.txt"
uc.dump_tree(win, tree_path)
report["tree"] = tree_path.name
(uc.LOGS / "step0-launch.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
print(json.dumps(report, ensure_ascii=False, indent=2))
