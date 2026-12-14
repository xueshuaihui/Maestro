"""Process evidence: Win32_Process CIM dump plus tasklist for a chosen PID.

Usage: python proc_snapshot.py <output.json> [pid_to_tasklist]
"""
import json
import subprocess
import sys
import time

PS = (
    "Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,"
    "CreationDate,CommandLine | ConvertTo-Json -Compress -Depth 3"
)


def run_ps():
    r = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command", PS],
        capture_output=True, text=True, timeout=60,
    )
    if r.returncode != 0:
        raise SystemExit("powershell CIM failed: " + r.stderr[:500])
    text = r.stdout.strip()
    if not text:
        return []
    data = json.loads(text)
    return data if isinstance(data, list) else [data]


def tasklist(pid):
    r = subprocess.run(
        ["tasklist", "/FI", f"PID eq {pid}", "/V", "/FO", "CSV"],
        capture_output=True, text=True, encoding="cp936", errors="replace", timeout=30,
    )
    return {"returncode": r.returncode, "stdout": r.stdout, "stderr": r.stderr}


def main():
    out = sys.argv[1]
    pid = int(sys.argv[2]) if len(sys.argv) > 2 else None
    procs = run_ps()
    relevant = []
    for p in procs:
        cmd = p.get("CommandLine") or ""
        name = p.get("Name") or ""
        if ("maestro" in name.lower() or "maestro-desktop.exe" in cmd.lower()
                or "--daemon" in cmd or "--type=renderer" in cmd):
            relevant.append(p)
    payload = {
        "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "total_processes": len(procs),
        "relevant_processes": relevant,
        "all_processes": procs,
        "tasklist_pid": pid,
        "tasklist": tasklist(pid) if pid is not None else None,
    }
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(json.dumps({
        "out": out,
        "relevant": [
            {"pid": p.get("ProcessId"), "ppid": p.get("ParentProcessId"),
             "name": p.get("Name"),
             "daemon": "--daemon" in (p.get("CommandLine") or ""),
             "renderer": "--type=renderer" in (p.get("CommandLine") or "")}
            for p in relevant
        ],
        "tasklist": payload["tasklist"],
    }, ensure_ascii=False))


if __name__ == "__main__":
    main()
