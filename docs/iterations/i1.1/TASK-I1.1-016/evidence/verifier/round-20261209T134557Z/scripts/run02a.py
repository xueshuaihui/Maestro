"""Scenario 016-02 part A: baseline, arm injection, run failure, refresh (before restart)."""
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
        "inj_rows": vlib.rows(vlib.inj_section(st)),
        "inj_ps": vlib.inj_section(st).get("ps"),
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
    base = snapshot("s02-baseline", shot="S02-01-baseline", fs="S02-baseline-fs")
    trace.append({"step": "baseline", "obs": base})

    arm_off = vlib.log_offset()
    trace.append({"step": "arm-injection", "offset": arm_off,
                  "click": vlib.click("Inject Failing Migration", wait=1.0),
                  "obs": snapshot("s02-armed")})
    trace[-1]["migrate_lines_since_offset"] = [
        ln for ln in vlib.log_since(arm_off) if "command=db.migrate" in ln]

    run_off = vlib.log_offset()
    trace.append({"step": "run-injected-migrate", "offset": run_off,
                  "click": vlib.click("Run Injected Migrate", wait=1.2)})
    st, err = vlib.wait_db_outcome("FAILED", timeout=30, tag="s02-failed-wait")
    trace[-1]["wait_error"] = err
    trace[-1]["obs"] = snapshot("s02-injection-run", shot="S02-02-injection-failed",
                                fs="S02-after-injection-fs")
    trace[-1]["migrate_log_lines"] = [
        ln for ln in vlib.log_since(run_off) if "command=db.migrate" in ln]

    trace.append({"step": "refresh-after-failure",
                  "click": vlib.click("Refresh DB Status", wait=1.2),
                  "obs": snapshot("s02-after-refresh", shot="S02-02b-after-refresh",
                                  fs="S02-after-refresh-fs")})

    out = os.path.join(ROUND, "scenarios", "S02-part-a-trace.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump({"steps": trace, "end_offset": vlib.log_offset()}, fh,
                  ensure_ascii=False, indent=1)
    print(json.dumps({"out": out, "steps": [s["step"] for s in trace],
                      "outcomes": [s.get("obs", {}).get("outcome") for s in trace]},
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
