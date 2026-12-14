#!/usr/bin/env python3
"""Independent G-CLIENT driver for TASK-I1.1-010.

Reads the real Maestro Desktop Client window through AXUIElement and actuates
real controls with AXPress. No IPC/API/CLI/mock call drives a scenario step.
"""
import datetime
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
EVID = HERE.parent
AXCTL = str(HERE / "axctl")
PID = int((EVID / "logs/client-pid.txt").read_text().strip())
RUNTIME = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop/runtime"

LABELS = [
    "Instance ID", "PID", "Parent PID", "State", "DB State", "Reason", "Heartbeat Seq",
    "Heartbeat At", "Started At", "Uptime (ms)", "Correlation ID", "Causation ID",
    "Log Schema", "Cross-process Trace", "Shutdown Result", "Shutdown Message",
    "Shutdown Correlation ID", "App", "Version", "Build Channel", "Commit", "Build ID",
    "Contract Version", "Data Source", "Mock Mode", "Product Version", "Version Contract",
    "Target Database", "Injection DB State", "Last Injection Code", "Unstartable Marker",
    "Injection Migration", "Failure Kind", "Injection Armed", "Last DB Result",
    "Last DB error", "Last DB Correlation ID", "Last DB Key", "Last Backup Id",
    "Last Restore Correlation ID", "Database State", "Schema Version",
    "Latest Schema Version", "Database File", "Unstartable", "Backup Dir", "Backup Count",
    "Applied Migrations", "Waived Migrations", "Result Kind", "Result State",
    "Result Backup ID", "Result Snapshot Path", "Result Metadata Path",
    "Result Schema Version", "Result Pre-restore Backup ID", "Result Correlation ID",
]
LINE_RE = re.compile(r"^(\s*)(AX\w+) T=\[(.*?)\] D=\[(.*?)\] V=\[(.*?)\] H=\[(.*?)\] ID=\[(.*?)\] A=\[(.*?)\]\s*$")


def now():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def dump():
    r = run([AXCTL, "dump", str(PID), "50"])
    if r.returncode != 0:
        raise RuntimeError("ax dump failed: %s %s" % (r.returncode, r.stderr))
    return r.stdout


def parsed(dmp):
    out = []
    for line in dmp.splitlines():
        m = LINE_RE.match(line)
        if m:
            out.append({
                "indent": len(m.group(1)), "role": m.group(2), "title": m.group(3),
                "desc": m.group(4), "value": m.group(5).replace("\\n", "\n").replace("\\t", "\t"),
                "help": m.group(6), "id": m.group(7), "actions": m.group(8),
            })
    return out


def section(dmp, title):
    items = parsed(dmp)
    for i, it in enumerate(items):
        if it["title"] == title:
            base = it["indent"]
            res = [it]
            for nxt in items[i + 1:]:
                if nxt["indent"] <= base:
                    break
                res.append(nxt)
            return res
    return []


def fields(dmp, title):
    vals = [x["value"] for x in section(dmp, title)
            if x["role"] in ("AXStaticText", "AXHeading") and x["value"]]
    d = {}
    for i, v in enumerate(vals):
        if v in LABELS and i + 1 < len(vals) and vals[i + 1] not in LABELS:
            d[v] = vals[i + 1]
    d["_values"] = vals
    return d


def raw_ipc(dmp):
    for x in section(dmp, "Last IPC response"):
        if x["value"].lstrip().startswith("{"):
            try:
                return json.loads(x["value"])
            except Exception:
                return {"_raw": x["value"]}
    return None


def daemon_procs():
    r = run(["pgrep", "-fl", "--", "--daemon"])
    rows = []
    for line in r.stdout.splitlines():
        m = re.match(r"(\d+)\s+(.*)", line)
        if not m:
            continue
        pid, cmd = int(m.group(1)), m.group(2)
        if "maestro-desktop --daemon" not in cmd:
            continue
        # Exclude unrelated concurrent e2e daemons with an explicit /tmp runtime dir.
        if "--runtime-dir" in cmd and "/tmp/" in cmd:
            continue
        rows.append({"pid": pid, "cmd": cmd})
    return rows


def publication():
    p = RUNTIME / "daemon.json"
    if not p.exists():
        return {"exists": False}
    raw = p.read_bytes()
    try:
        obj = json.loads(raw)
        if "token" in obj:
            obj["token"] = "[REDACTED]"
    except Exception:
        obj = {"_unparsed": True}
    lock = RUNTIME / "daemon.lock"
    return {
        "exists": True,
        "sha256": hashlib.sha256(raw).hexdigest(),
        "redacted": obj,
        "lock_exists": lock.exists(),
        "lock_sha256": hashlib.sha256(lock.read_bytes()).hexdigest() if lock.exists() else None,
    }


def logcounts():
    out = {}
    for p in sorted((EVID / "logs").glob("*.log")):
        out[p.name] = sum(1 for _ in p.open(errors="replace"))
    return out


def snapshot(label, write_file=True):
    dmp = dump()
    snap = {
        "timestamp_utc": now(), "label": label, "client_pid": PID,
        "daemon_health": fields(dmp, "Daemon Health"),
        "build_runtime": fields(dmp, "Build & Runtime"),
        "failure_injection": fields(dmp, "Failure Injection (diagnostics only)"),
        "database": fields(dmp, "Database (diagnostics)"),
        "last_ipc_response": raw_ipc(dmp),
        "os_daemon_processes": daemon_procs(),
        "publication": publication(),
        "log_line_counts": logcounts(),
    }
    if write_file:
        safe = re.sub(r"[^A-Za-z0-9._-]", "_", label)
        (EVID / "logs" / ("snapshot-" + safe + ".json")).write_text(
            json.dumps(snap, ensure_ascii=False, indent=2))
    return snap


def compact(snap):
    dh = snap["daemon_health"]
    br = snap["build_runtime"]
    inj = snap["failure_injection"]
    ipc = snap["last_ipc_response"] or {}
    return (
        "ts={ts} state={state} reason={reason} iid={iid} pid={pid} ppid={ppid} hb={hb} "
        "cid={cid} cause={cause} schema={schema} shutdown={shutdown}/{shutdown_cid} "
        "commit={commit} build={build} last_code={last_code} target_db={target_db} "
        "os_daemons={osds} ipc_cid={ipc_cid} ipc_cause={ipc_cause} stopped={stopped}"
    ).format(
        ts=snap["timestamp_utc"], state=dh.get("State"), reason=dh.get("Reason"),
        iid=dh.get("Instance ID"), pid=dh.get("PID"), ppid=dh.get("Parent PID"),
        hb=dh.get("Heartbeat Seq"), cid=dh.get("Correlation ID"),
        cause=dh.get("Causation ID"), schema=dh.get("Log Schema"),
        shutdown=dh.get("Shutdown Result"), shutdown_cid=dh.get("Shutdown Correlation ID"),
        commit=br.get("Commit"), build=br.get("Build ID"),
        last_code=inj.get("Last Injection Code"), target_db=inj.get("Target Database"),
        osds=[p["pid"] for p in snap["os_daemon_processes"]],
        ipc_cid=ipc.get("correlation_id"), ipc_cause=ipc.get("causation_id"),
        stopped=(snap["publication"].get("redacted") or {}).get("stopped"),
    )


def press(title):
    r = run([AXCTL, "press", str(PID), title])
    entry = "%s PRESS[%s] exit=%s stdout=%s stderr=%s\n" % (
        now(), title, r.returncode, r.stdout.strip(), r.stderr.strip())
    with (EVID / "logs/actions.log").open("a") as f:
        f.write(entry)
    print(entry.strip())
    return r


def front():
    r = run([AXCTL, "front", str(PID)])
    with (EVID / "logs/actions.log").open("a") as f:
        f.write("%s FRONT exit=%s out=%s\n" % (now(), r.returncode, r.stdout.strip()))
    return r


def shot(name, wait=0.4):
    front()
    time.sleep(wait)
    p = EVID / "screenshots" / (name + ".png")
    r = run(["/usr/sbin/screencapture", "-x", str(p)])
    print("SHOT %s exit=%s bytes=%s" % (
        p.name, r.returncode, p.stat().st_size if p.exists() else -1))
    return p


def note(text):
    with (EVID / "logs/actions.log").open("a") as f:
        f.write(now() + " NOTE " + text + "\n")
    print("NOTE " + text)


def step(scenario, step_id, action, expected, snap, screenshot, ok, actual_extra=""):
    rec = {
        "timestamp_utc": snap["timestamp_utc"], "scenario_id": scenario, "step_id": step_id,
        "action": action, "expected": expected,
        "actual": compact(snap), "actual_extra": actual_extra,
        "result": "PASS" if ok else "FAIL",
        "screenshot": str(screenshot) if screenshot else None,
        "snapshot": "logs/snapshot-%s.json" % re.sub(r"[^A-Za-z0-9._-]", "_", snap["label"]),
    }
    with (EVID / "logs/scenario-steps.ndjson").open("a") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print("%s %s %s :: %s" % (step_id, rec["result"], action, rec["actual"]))
    return rec


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "compact":
        print(compact(snapshot("transient", write_file=False)))
    elif cmd == "snapshot":
        s = snapshot(sys.argv[2] if len(sys.argv) > 2 else "manual")
        print(compact(s))
    elif cmd == "dump":
        print(dump())
    elif cmd == "press":
        sys.exit(0 if press(sys.argv[2]).returncode == 0 else 1)
    elif cmd == "shot":
        shot(sys.argv[2])
    elif cmd == "front":
        sys.exit(0 if front().returncode == 0 else 1)
    elif cmd == "procs":
        print(json.dumps(daemon_procs(), indent=2))
    elif cmd == "note":
        note(sys.argv[2])
    else:
        print("unknown", cmd)
        sys.exit(2)
