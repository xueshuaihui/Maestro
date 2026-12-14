"""Scenario 016-01 part A: refresh, migrate, NOOP, same-key migrate replay, backup, backup replay.

All actions are real GUI clicks through vlib (UIA geometry + Win32 input).
"""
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


def snapshot(tag, shot=None, fs=None):
    foreground()
    st = vlib.cdp(tag)
    out = {
        "tag": tag,
        "out": st["_out"],
        "outcome": vlib.outcome_line(st),
        "db_rows": vlib.rows(vlib.db_section(st)),
        "db_ps": vlib.db_section(st).get("ps"),
        "backup_table": vlib.db_section(st).get("table"),
        "checkbox_replay": vlib.checkbox(vlib.db_section(st), "Reuse last key (replay)"),
        "idempotency_line": st.get("idempotency_line"),
    }
    if shot:
        out["shot"] = vlib.shot(shot)
    if fs:
        target = os.path.join(ROUND, "scenarios", fs + ".json")
        r = subprocess.run(
            [sys.executable, os.path.join(HERE, "fscheck.py"), target],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60,
        )
        out["fs"] = {"out": target, "returncode": r.returncode,
                     "summary": r.stdout.strip().splitlines()[-1:]}
    return out


def main():
    trace = []
    start_offset = vlib.log_offset()
    trace.append({"step": "refresh-initial", "offset": start_offset,
                  "click": vlib.click("Refresh DB Status", wait=1.2),
                  "obs": snapshot("s01-refresh")})

    off = vlib.log_offset()
    trace.append({"step": "migrate", "offset": off,
                  "click": vlib.click("Create / Migrate", wait=1.0)})
    st, err = vlib.wait_db_outcome("MIGRATED", timeout=30, tag="s01-migrate-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s01-migrate", shot="S01-02-after-migrate",
                                fs="S01-after-migrate-fs")

    trace.append({"step": "refresh-ready",
                  "click": vlib.click("Refresh DB Status", wait=1.2),
                  "obs": snapshot("s01-refresh-ready")})

    off = vlib.log_offset()
    trace.append({"step": "migrate-noop", "offset": off,
                  "click": vlib.click("Create / Migrate", wait=1.0)})
    st, err = vlib.wait_db_outcome("NOOP", timeout=30, tag="s01-noop-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s01-noop")

    trace.append({"step": "check-replay-migrate",
                  "click": vlib.click("Reuse last key (replay)", wait=0.6),
                  "obs": snapshot("s01-replay-checked")})

    off = vlib.log_offset()
    trace.append({"step": "migrate-replay", "offset": off,
                  "click": vlib.click("Create / Migrate", wait=1.0)})
    st, err = vlib.wait_db_outcome("IDEMPOTENT_REPLAY", timeout=30, tag="s01-migrate-replay-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s01-migrate-replay")

    trace.append({"step": "uncheck-replay-backup",
                  "click": vlib.click("Reuse last key (replay)", wait=0.6),
                  "obs": snapshot("s01-replay-unchecked")})

    off = vlib.log_offset()
    trace.append({"step": "backup", "offset": off,
                  "click": vlib.click("Backup Now", wait=1.0)})
    st, err = vlib.wait_db_outcome("BACKED_UP", timeout=30, tag="s01-backup-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s01-backup", shot="S01-02b-backup",
                                fs="S01-after-backup1-fs")

    trace.append({"step": "check-replay-backup",
                  "click": vlib.click("Reuse last key (replay)", wait=0.6),
                  "obs": snapshot("s01-backup-replay-checked")})

    off = vlib.log_offset()
    trace.append({"step": "backup-replay", "offset": off,
                  "click": vlib.click("Backup Now", wait=1.0)})
    st, err = vlib.wait_db_outcome("IDEMPOTENT_REPLAY", timeout=30, tag="s01-backup-replay-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s01-backup-replay", fs="S01-after-backup-replay-fs")

    trace.append({"step": "uncheck-replay-restore",
                  "click": vlib.click("Reuse last key (replay)", wait=0.6),
                  "obs": snapshot("s01-before-restore")})

    out = os.path.join(ROUND, "scenarios", "S01-part-a-trace.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump({"start_offset": start_offset, "end_offset": vlib.log_offset(),
                   "steps": trace}, fh, ensure_ascii=False, indent=1)
    print(json.dumps({"out": out, "steps": [s["step"] for s in trace],
                      "outcomes": [s.get("obs", {}).get("outcome") for s in trace]},
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
