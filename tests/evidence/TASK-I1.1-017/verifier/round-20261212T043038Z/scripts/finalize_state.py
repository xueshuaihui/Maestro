"""Write final file manifest, redacted daemon state, close-session log, launch history."""
import hashlib
import json
import os
import shutil
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROUND = os.path.dirname(HERE)
PROFILE = os.path.join(os.environ["LOCALAPPDATA"], "local.maestro.desktop")
LOG_DIR = os.path.join(ROUND, "logs")
ARC = os.path.join(ROUND, "archive", "after-005-backfill-20261210T1504Z")
os.makedirs(ARC, exist_ok=True)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def walk(root, rel=""):
    out = []
    if not os.path.isdir(root):
        return out
    for name in sorted(os.listdir(root)):
        p = os.path.join(root, name)
        r = os.path.join(rel, name) if rel else name
        if os.path.isfile(p):
            out.append({"relative": r, "path": p, "bytes": os.path.getsize(p),
                        "sha256": sha256(p)})
        elif os.path.isdir(p):
            out += walk(p, r)
    return out


files = []
for name in ("maestro.db", "backups", "migrations", "diagnostics"):
    p = os.path.join(PROFILE, name)
    if os.path.isfile(p):
        files.append({"relative": name, "path": p, "bytes": os.path.getsize(p),
                      "sha256": sha256(p)})
    elif os.path.isdir(p):
        files += walk(p, name)

manifest = {
    "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "profile_root": PROFILE,
    "file_count": len(files),
    "files": files,
}
with open(os.path.join(LOG_DIR, "final-file-manifest.json"), "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, ensure_ascii=False, indent=1)

for item in files:
    src = item["path"]
    dst = os.path.join(ARC, item["relative"])
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(src, dst)

daemon = json.load(open(os.path.join(PROFILE, "runtime", "daemon.json"), encoding="utf-8"))
daemon["token"] = "[REDACTED]"
with open(os.path.join(LOG_DIR, "daemon-final-redacted.json"), "w", encoding="utf-8") as fh:
    json.dump(daemon, fh, ensure_ascii=False, indent=1)

close_md = """# Graceful close timeline (real title-bar close button)

| Session | Client PID | Daemon PID | Daemon instance | Started (UTC) | Closed (UTC) | Orphan daemon |
| --- | --- | --- | --- | --- | --- | --- |
| 016-01 + 016-02 first leg | 12092 | 16284 | inst-3f9c-ce742e1ac77d0d20 | 14:48:43Z | 14:56:08Z | no |
| 016-02 restart + 016-03 | 4340 | 19436 | inst-4bec-a724600243b40629 | 14:56:35Z | 14:59:12Z | no |
| 005-01 + 005-02 first leg | 28300 | 10188 | inst-27cc-ec5fd9f8a8677fd | 14:59:41Z | 15:03:14Z | no |
| 005-02 restart | 5672 | 14624 | inst-3920-7ee059898cd01ca8 | 15:03:34Z | 15:03:57Z | no |

All four closes were real mouse clicks on the `关闭` title-bar button via `close_client.py`.
The final `process/final-close.json` snapshot shows 0 `maestro-desktop.exe` processes and 0
WebView2 renderers using the app profile. `daemon.json` is `stopped: true` after the final close.
"""

launch_md = """# Host launch history — `round-20261209T134557Z`

## Host-launch failures (not product failures)

Two clean attempts used the verbatim recipe: `launch.cmd` + `forward.cmd` copied from the committed
round-1 scripts with only the worktree/round path substituted, launched from Git Bash as
`cmd //c start "" "<round>\\scripts\\forward.cmd"` at **14:43:27Z** and **14:45:10Z**.
Neither attempt created a `maestro-desktop.exe` process, an app WebView2 `--type=renderer`,
or a `Tauri Window`; `logs/client-stdout.log` stayed empty. The process census is preserved in
`process/pre-launch-current.json` (287 processes; no app processes). These are recorded as
host-launch failures and are **not** evidence about the client under test.

A marker probe at **14:46:28Z** (`scripts/_probe-forward.cmd` → `_probe_explorer.cmd`) wrote
`logs/_probe-explorer.txt = PROBE_RAN`, proving that the `cmd start` → `explorer.exe` → `.cmd`
forwarding channel itself works on this host.

## Working launch channel

At **14:47:25Z** the same forwarding channel was used with a marked pair
(`scripts/_probe-forward2.cmd` → `scripts/_probe-launch.cmd`). It sets the same `EXE`, the same
round log path and the same `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`;
only a marker line was added. This produced:

- `maestro-desktop.exe` PID 12092 and WebView2 `--type=renderer` PID 3888, both with the app profile;
- window class `Tauri Window`, title `Maestro Desktop Client`, HWND 1705618;
- after real navigation to Dev / Diagnostics, `uia/launch-health-navigated.json` reports
  `total_nodes=351`, `uia_text_item_count=229` (>100);
- UI Build & Runtime: Commit `36e7ea8709b672f01394f798d203f07ef3d4497c`, Contract `1.5.0`,
  Data Source `TAURI_IPC_REAL`, Mock `DISABLED`.

All later launches used this same `explorer.exe`-forwarded `.cmd` channel. No scenario evidence was
collected from a blank-window launch. The earlier blank-window screenshot
`screenshots/launch-00-blank.png` belongs to the pre-round direct-launch failure and is retained
only as a record of the host issue.
"""

with open(os.path.join(LOG_DIR, "close-sessions.md"), "w", encoding="utf-8") as fh:
    fh.write(close_md)
with open(os.path.join(LOG_DIR, "host-launch-history.md"), "w", encoding="utf-8") as fh:
    fh.write(launch_md)

print(json.dumps({"manifest_files": len(files), "archive": ARC,
                  "close_log": "logs/close-sessions.md",
                  "launch_history": "logs/host-launch-history.md"}, ensure_ascii=False))
