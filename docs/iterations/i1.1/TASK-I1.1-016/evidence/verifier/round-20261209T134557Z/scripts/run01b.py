"""Scenario 016-01 part B: backup replay, restore dialog, confirm gate, successful restore."""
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
B1 = "backup-v1_4_0-1796914328192772700"
RADIO = "Select backup %s for restore" % B1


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
        "modal": st.get("modal"),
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
        out["fs"] = {"out": target, "returncode": r.returncode}
    return out


def main():
    trace = []

    trace.append({"step": "check-replay-backup",
                  "click": vlib.click("Reuse last key (replay)", wait=0.6),
                  "obs": snapshot("s01-backup-replay-checked")})

    off = vlib.log_offset()
    trace.append({"step": "backup-replay", "offset": off,
                  "click": vlib.click("Backup Now", wait=1.0)})
    st, err = vlib.wait_db_outcome("IDEMPOTENT_REPLAY", timeout=30, tag="s01-backup-replay-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s01-backup-replay", fs="S01-after-backup-replay-fs")

    trace.append({"step": "uncheck-replay",
                  "click": vlib.click("Reuse last key (replay)", wait=0.6),
                  "obs": snapshot("s01-before-restore")})

    trace.append({"step": "select-B1",
                  "click": vlib.click(RADIO, wait=0.6),
                  "obs": snapshot("s01-selected-b1")})

    trace.append({"step": "open-restore-dialog",
                  "click": vlib.click("Restore…", wait=1.0),
                  "obs": snapshot("s01-restore-dialog", shot="S01-03-restore-dialog")})

    off_disabled = vlib.log_offset()
    trace.append({"step": "click-disabled-confirm", "offset": off_disabled,
                  "click": vlib.click("Confirm Restore", wait=1.0),
                  "obs": snapshot("s01-disabled-confirm")})
    trace[-1]["new_restore_log_lines"] = vlib.log_since(off_disabled)

    trace.append({"step": "cancel-dialog",
                  "click": vlib.click("Cancel", wait=0.8),
                  "obs": snapshot("s01-after-cancel")})

    trace.append({"step": "reopen-restore-dialog",
                  "click": vlib.click("Restore…", wait=1.0),
                  "obs": snapshot("s01-restore-dialog2")})

    trace.append({"step": "tick-confirmation",
                  "click": vlib.click("I understand this replaces the current database", wait=0.6),
                  "obs": snapshot("s01-restore-checked", shot="S01-03b-restore-checked")})

    off_restore = vlib.log_offset()
    trace.append({"step": "confirm-restore", "offset": off_restore,
                  "click": vlib.click("Confirm Restore", wait=1.2)})
    st, err = vlib.wait_db_outcome("RESTORED", timeout=30, tag="s01-restored-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s01-restored", shot="S01-04-restored",
                                fs="S01-after-restore-fs")
    trace[-1]["new_restore_log_lines"] = [
        ln for ln in vlib.log_since(off_restore) if "command=db.restore" in ln]

    out = os.path.join(ROUND, "scenarios", "S01-part-b-trace.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump({"steps": trace, "end_offset": vlib.log_offset()}, fh,
                  ensure_ascii=False, indent=1)
    print(json.dumps({"out": out, "steps": [s["step"] for s in trace],
                      "outcomes": [s.get("obs", {}).get("outcome") for s in trace]},
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
