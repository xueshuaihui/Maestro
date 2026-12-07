"""Assert the WebView2 renderer really exists for the tested client process.

Reads the PowerShell Win32_Process snapshot (WMI cannot be called from Bash
because PowerShell invoked from Bash is blocked on this host) and resolves the
real parent chain: renderer <- browser <- host exe.
"""

import json
import os
import sys

from uia_common import LOG_DIR, now, write_json


def load(name):
    with open(os.path.join(LOG_DIR, name), "r", encoding="utf-8-sig") as handle:
        return json.load(handle)


def main(snapshot_name, out_name):
    procs = load(snapshot_name)
    by_pid = {int(p["ProcessId"]): p for p in procs}
    hosts = [p for p in procs if (p.get("Name") or "").lower() == "maestro-desktop.exe"]
    host_pids = {int(p["ProcessId"]) for p in hosts}

    renderers = []
    for proc in procs:
        if (proc.get("Name") or "").lower() != "msedgewebview2.exe":
            continue
        cmd = proc.get("CommandLine") or ""
        if "--type=renderer" not in cmd:
            continue
        chain = []
        cursor = int(proc["ProcessId"])
        seen = set()
        while cursor and cursor not in seen and cursor in by_pid:
            seen.add(cursor)
            parent = int(by_pid[cursor]["ParentProcessId"] or 0)
            chain.append("%s#%d" % (by_pid[cursor].get("Name"), cursor))
            if parent in host_pids:
                chain.append("maestro-desktop#%d" % parent)
                cursor = parent
                break
            cursor = parent
        renderers.append(
            {
                "renderer_pid": int(proc["ProcessId"]),
                "parent_pid": int(proc["ParentProcessId"] or 0),
                "chain": chain,
                "belongs_to_tested_client": (chain[-1] if chain else "")
                in ("maestro-desktop#%d" % pid for pid in host_pids),
            }
        )

    browsers = []
    for proc in procs:
        if (proc.get("Name") or "").lower() != "msedgewebview2.exe":
            continue
        cmd = proc.get("CommandLine") or ""
        if "--type=browser" not in cmd:
            continue
        browsers.append(
            {
                "browser_pid": int(proc["ProcessId"]),
                "parent_pid": int(proc["ParentProcessId"] or 0),
                "parent_name": (by_pid.get(int(proc["ParentProcessId"] or 0)) or {}).get("Name"),
            }
        )

    owned = [r for r in renderers if r["belongs_to_tested_client"]]
    result = {
        "captured_utc": now(),
        "snapshot": snapshot_name,
        "host_processes": [
            {
                "pid": int(p["ProcessId"]),
                "parent_pid": int(p["ParentProcessId"] or 0),
                "parent_name": (by_pid.get(int(p["ParentProcessId"] or 0)) or {}).get("Name"),
                "executable_path": p.get("ExecutablePath"),
                "command_line": p.get("CommandLine"),
            }
            for p in hosts
        ],
        "webview2_browsers": browsers,
        "webview2_renderers": renderers,
        "renderer_count_total": len(renderers),
        "renderer_owned_by_tested_client": len(owned),
        "assertion": "PASS" if owned else "FAIL",
    }
    write_json(out_name, result)
    print(json.dumps({k: result[k] for k in ("renderer_count_total", "renderer_owned_by_tested_client", "assertion")}, ensure_ascii=False))
    for item in owned:
        print("chain: " + " <- ".join(item["chain"]))
    return 0 if owned else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
