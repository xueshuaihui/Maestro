"""Environment probe: open the Windows Widgets panel (a WebView2 host) and check
whether a brand-new WebView2 instance is able to create a renderer process.

This is environment attribution only; it is not product evidence.
"""
import ctypes
import json
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_common as uc

user32 = ctypes.windll.user32
KEYEVENTF_KEYUP = 0x0002
VK_LWIN = 0x5B
VK_W = 0x57


def webviews() -> dict:
    ps = (
        "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | "
        "ForEach-Object { $t = if ($_.CommandLine -match '--type=([a-z-]+)') { $matches[1] } else { 'browser' }; "
        "\"$($_.ProcessId)|$($_.ParentProcessId)|$t\" }"
    )
    out = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout
    rows = []
    for line in out.splitlines():
        parts = line.strip().split("|")
        if len(parts) == 3:
            rows.append({"pid": parts[0], "ppid": parts[1], "type": parts[2]})
    return {"rows": rows,
            "browsers": sorted({r["pid"] for r in rows if r["type"] == "browser"}),
            "renderers": sorted({r["pid"] for r in rows if r["type"] == "renderer"})}


before = webviews()
user32.keybd_event(VK_LWIN, 0, 0, 0)
user32.keybd_event(VK_W, 0, 0, 0)
user32.keybd_event(VK_W, 0, KEYEVENTF_KEYUP, 0)
user32.keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, 0)
time.sleep(6)
after = webviews()

new_browsers = [b for b in after["browsers"] if b not in before["browsers"]]
new_rows = [r for r in after["rows"] if r["pid"] not in {x["pid"] for x in before["rows"]}]
new_browser_pids = set(new_browsers)
new_renderers_for_new = [r for r in new_rows if r["type"] == "renderer" and r["ppid"] in new_browser_pids]

# close the panel
user32.keybd_event(0x1B, 0, 0, 0)  # ESC down
user32.keybd_event(0x1B, 0, KEYEVENTF_KEYUP, 0)

record = {
    "utc": uc.utc_now(),
    "before_browser_count": len(before["browsers"]),
    "before_renderer_count": len(before["renderers"]),
    "new_browser_pids": new_browsers,
    "new_process_rows": new_rows,
    "new_browser_got_renderer": bool(new_renderers_for_new),
    "new_renderer_rows": new_renderers_for_new,
}
(uc.LOGS / "env-webview2-probe.json").write_text(json.dumps(record, indent=2), encoding="utf-8")
print(json.dumps(record, indent=2))
