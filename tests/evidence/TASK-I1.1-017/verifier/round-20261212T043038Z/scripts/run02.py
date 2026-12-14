"""CLIENT-TASK-I1.1-017-02 (AC-02): Shutdown Daemon via the real bridge.

Frozen steps: S02-01 RUNNING -> S02-02 after Shutdown Daemon -> S02-03 OS exit +
STOPPED publication -> S02-04 second Shutdown = ALREADY_STOPPED with a new cid
and no second OS exit -> S02-05 Start / Reconnect restores a real daemon.
"""
import json
import os
import time

import s17

OUT = os.path.join(s17.SCEN_DIR, "s02.json")
ev = {"scenario": "CLIENT-TASK-I1.1-017-02", "started_utc": s17.utc(), "steps": []}


def health_state():
    st = s17.dom("s02-poll", save=False)
    return st, s17.health(st), s17.health_line(st)


# --- S02-01 ---------------------------------------------------------------
vlib_meta = s17.focus_health()
st0 = s17.dom("s02-01-initial")
h0 = s17.health(st0)
line0 = s17.health_line(st0)
ev["steps"].append({
    "step": "S02-01 record State=RUNNING and PID before shutdown",
    "at_utc": s17.utc(), "health": h0, "health_line": line0, "scroll_top_click": vlib_meta,
    "view": s17.focus_health(), "screenshot": s17.shot("S02-01"),
})
daemon_before = [p for p in s17.maestro_procs() if p["pid"] == int(h0.get("PID") or 0)]
ev["daemon_process_before"] = daemon_before
ev["publication_before"] = s17.publication()
off = s17.log_size()
ev["log_offset_L"] = off

# --- S02-02 first Shutdown Daemon ------------------------------------------
click1 = s17.click("Shutdown Daemon", wait=0.2)
deadline = time.time() + 30
h1 = None
while time.time() < deadline:
    try:
        _, h1, line1 = health_state()
        if (h1.get("Shutdown Result") or "").strip() not in ("", "—"):
            break
    except Exception:
        pass
    time.sleep(0.3)
time.sleep(1.2)
st1 = s17.dom("s02-02-after-shutdown")
h1 = s17.health(st1)
ev["steps"].append({
    "step": "S02-02 click Shutdown Daemon and read back Shutdown Result/Message/cid",
    "click": click1, "at_utc": s17.utc(),
    "shutdown_result": h1.get("Shutdown Result"),
    "shutdown_message": h1.get("Shutdown Message"),
    "shutdown_correlation_id": h1.get("Shutdown Correlation ID"),
    "health_after": h1, "health_line_after": s17.health_line(st1),
    "view": s17.focus_health(), "screenshot": s17.shot("S02-02"),
})

# --- S02-03 OS exit + publication STOPPED ----------------------------------
gone = False
deadline = time.time() + 20
while time.time() < deadline:
    pids = [p["pid"] for p in s17.maestro_procs()]
    gone = int(h0.get("PID") or 0) not in pids
    if gone:
        break
    time.sleep(0.4)
pub1 = s17.publication()
ev["steps"].append({
    "step": "S02-03 OS process table + runtime publication after shutdown",
    "daemon_exited": gone, "procs": s17.maestro_procs(), "tasklist": s17.tasklist_all(),
    "publication": pub1, "publication_redacted": s17.redact(pub1.get("doc")),
    "health_after": h1, "health_line_after": s17.health_line(st1),
    "view": s17.focus_health(), "screenshot": s17.shot("S02-03"),
})
ev["shutdown_log_lines"] = s17.log_since(off)

# --- S02-04 second Shutdown Daemon ----------------------------------------
off2 = s17.log_size()
click2 = s17.click("Shutdown Daemon", wait=0.2)
deadline = time.time() + 30
h2 = h1
while time.time() < deadline:
    try:
        stx, hx, _ = health_state()
        if (hx.get("Shutdown Correlation ID") or "") != (h1.get("Shutdown Correlation ID") or ""):
            h2 = hx
            break
    except Exception:
        pass
    time.sleep(0.3)
time.sleep(0.8)
st2 = s17.dom("s02-04-second-shutdown")
h2 = s17.health(st2)
lines2 = s17.log_since(off2)
ev["steps"].append({
    "step": "S02-04 click Shutdown Daemon again (expect ALREADY_STOPPED, new cid)",
    "click": click2, "at_utc": s17.utc(),
    "shutdown_result": h2.get("Shutdown Result"),
    "shutdown_message": h2.get("Shutdown Message"),
    "shutdown_correlation_id": h2.get("Shutdown Correlation ID"),
    "previous_cid": h1.get("Shutdown Correlation ID"),
    "new_cid": (h2.get("Shutdown Correlation ID") != h1.get("Shutdown Correlation ID")),
    "health_after": h2, "health_line_after": s17.health_line(st2),
    "procs": s17.maestro_procs(),
    "publication": s17.publication(),
    "log_lines": lines2,
    "view": s17.focus_health(), "screenshot": s17.shot("S02-04"),
})

# --- S02-05 Start / Reconnect Daemon --------------------------------------
off3 = s17.log_size()
click3 = s17.click("Start / Reconnect Daemon", wait=0.3)
deadline = time.time() + 45
h3 = h2
while time.time() < deadline:
    try:
        stx, hx, _ = health_state()
        if hx.get("State") == "RUNNING" and hx.get("PID") not in (None, "", "—"):
            h3 = hx
            break
    except Exception:
        pass
    time.sleep(0.4)
time.sleep(0.8)
st3 = s17.dom("s02-05-restored")
h3 = s17.health(st3)
ev["steps"].append({
    "step": "S02-05 click Start / Reconnect Daemon to restore for scenario 03",
    "click": click3, "at_utc": s17.utc(),
    "health": h3, "health_line": s17.health_line(st3),
    "procs": s17.maestro_procs(),
    "publication": s17.publication(),
    "log_lines": s17.log_since(off3)[:20],
    "view": s17.focus_health(), "screenshot": s17.shot("S02-05"),
})

ev["ended_utc"] = s17.utc()
with open(OUT, "w", encoding="utf-8") as fh:
    json.dump(ev, fh, ensure_ascii=False, indent=1)
print(json.dumps({k: ev["steps"][i].get(k) for i, k in [
    (0, "health"), (1, "shutdown_result"), (1, "shutdown_message"), (1, "shutdown_correlation_id"),
    (2, "daemon_exited"), (3, "shutdown_result"), (3, "shutdown_correlation_id"), (3, "new_cid"),
    (4, "health")]}, ensure_ascii=False, indent=1))
