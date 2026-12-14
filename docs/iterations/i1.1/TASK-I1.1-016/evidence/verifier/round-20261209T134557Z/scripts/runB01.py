"""005-01 backfill: fresh-profile migrate, backup, independent probe, NOOP."""
import ctypes
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import vlib  # noqa: E402
import winctrl  # noqa: E402

ROUND = os.path.dirname(HERE)
LOG = os.path.join(ROUND, "logs", "client-diagnostic.log")
vlib.LOG_PATH = LOG


def foreground():
    ctypes.windll.user32.SetForegroundWindow(winctrl.hwnd())
    time.sleep(0.35)


def snapshot(tag, shot=None, fs=None, db_path=None):
    foreground()
    st = vlib.cdp(tag)
    out = {
        "tag": tag,
        "out": st["_out"],
        "outcome": vlib.outcome_line(st),
        "db_rows": vlib.rows(vlib.db_section(st)),
        "daemon_rows": vlib.rows(st["sections"]["Daemon Health"]),
        "table": vlib.db_section(st).get("table"),
    }
    if shot:
        out["shot"] = vlib.shot(shot)
    if fs:
        target = os.path.join(ROUND, "scenarios", fs + ".json")
        args = [sys.executable, os.path.join(HERE, "fscheck.py"), target]
        if db_path:
            args.append(db_path)
        r = subprocess.run(args, capture_output=True, text=True,
                           encoding="utf-8", errors="replace", timeout=60)
        out["fs"] = {"out": target, "returncode": r.returncode}
    return out


def main():
    trace = []
    off = vlib.log_offset()
    trace.append({"step": "migrate", "offset": off,
                  "click": vlib.click("Create / Migrate", wait=1.2)})
    st, err = vlib.wait_db_outcome("MIGRATED", timeout=30, tag="B01-migrate-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("B01-migrate", shot="B01-01-migrated",
                                fs="B01-after-migrate-fs")
    pid = trace[-1]["obs"]["daemon_rows"].get("PID")
    if pid and pid.isdigit():
        target = os.path.join(ROUND, "process", "B01-tasklist.json")
        r = subprocess.run(
            [sys.executable, os.path.join(HERE, "proc_snapshot.py"), target, pid],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=90)
        trace[-1]["tasklist"] = {"out": target, "pid": pid, "returncode": r.returncode}

    off = vlib.log_offset()
    trace.append({"step": "backup", "offset": off,
                  "click": vlib.click("Backup Now", wait=1.2)})
    st, err = vlib.wait_db_outcome("BACKED_UP", timeout=30, tag="B01-backup-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("B01-backup", shot="B01-02-backup",
                                fs="B01-after-backup-fs")
    snap_path = trace[-1]["obs"]["db_rows"].get("Result Snapshot Path")
    if snap_path and snap_path != "—":
        trace[-1]["obs"]["independent_probe"] = snapshot(
            "B01-backup-probe", fs="B01-backup-probe", db_path=snap_path)

    off = vlib.log_offset()
    trace.append({"step": "noop-migrate", "offset": off,
                  "click": vlib.click("Create / Migrate", wait=1.2)})
    st, err = vlib.wait_db_outcome("NOOP", timeout=30, tag="B01-noop-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("B01-noop", shot="B01-03-noop")

    out = os.path.join(ROUND, "scenarios", "B01-trace.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump({"steps": trace, "end_offset": vlib.log_offset()}, fh,
                  ensure_ascii=False, indent=1)
    print(json.dumps({"out": out, "steps": [s["step"] for s in trace],
                      "outcomes": [s.get("obs", {}).get("outcome") for s in trace]},
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
