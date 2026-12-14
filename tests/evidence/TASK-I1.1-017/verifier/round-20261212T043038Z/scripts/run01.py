"""CLIENT-TASK-I1.1-017-01 (AC-01): Daemon Health via real bridge round trips.

Frozen steps (docs/iterations/i1.1/TASK-I1.1-017/TASK-EXECUTION-PLAN.yaml):
  S01-01 initial Daemon Health  -> S01-02 after Refresh Health ->
  S01-03 after Start / Reconnect Daemon -> S01-04 raw system.getStatus JSON.
Real hardware mouse clicks; every value read back from the renderer DOM and
cross-checked against the OS process table and runtime/daemon.json.
"""
import json
import os
import sys
import time

import s17

OUT = os.path.join(s17.SCEN_DIR, "s01.json")
ev = {"scenario": "CLIENT-TASK-I1.1-017-01", "started_utc": s17.utc(), "steps": []}


def snap(tag, shot=None):
    st = s17.dom(tag)
    item = {
        "tag": tag,
        "at_utc": s17.utc(),
        "health": s17.health(st),
        "health_line": s17.health_line(st),
        "cdp_ms": st.get("_cdp_ms"),
    }
    if shot:
        item["screenshot"] = s17.shot(shot)
    return item, st


def watch_cids(seconds=2.6, poll=0.15):
    """Rapid health-row sampling: which correlation id is painted, and when."""
    out = []
    end = time.time() + seconds
    while time.time() < end:
        try:
            st = s17.dom("watch", save=False)
            h = s17.health(st)
            out.append({"t": round(time.time() - start, 3),
                        "cid": h.get("Correlation ID"),
                        "pid": h.get("PID"),
                        "state": h.get("State")})
        except Exception as exc:
            out.append({"t": round(time.time() - start, 3), "error": str(exc)[:120]})
        time.sleep(poll)
    return out


# --- step 1: initial state ---------------------------------------------------
initial, st0 = snap("s01-01-initial", "S01-01")
ev["steps"].append({"step": "S01-01 record initial Daemon Health", **initial})
ev["initial_build_rows"] = s17.build_rows(st0)
ev["procs_before"] = s17.maestro_procs()
ev["tasklist_before"] = s17.tasklist_all()
ev["publication_before"] = s17.publication()

# --- step 2: Refresh Health --------------------------------------------------
off = s17.log_size()
t0 = time.time()
click_refresh = s17.click("Refresh Health", wait=0.15)
start = time.time()
cids_refresh = watch_cids(2.6)
after_refresh, st1 = snap("s01-02-refresh", "S01-02")
lines_after_refresh = s17.log_since(off)
ev["steps"].append({
    "step": "S01-02 click Refresh Health (real mouse) and read back",
    "click": click_refresh, "cid_timeline": cids_refresh,
    "health": after_refresh["health"], "health_line": after_refresh["health_line"],
    "screenshot": after_refresh["screenshot"],
    "log_offset_before": off,
    "log_lines_since_ms": round((time.time() - t0) * 1000),
    "log_lines": lines_after_refresh[:12],
})

# --- step 3: Start / Reconnect Daemon ---------------------------------------
off2 = s17.log_size()
click_start = s17.click("Start / Reconnect Daemon", wait=0.2)
tstart = time.time()
prev_pid = s17.health(st1).get("PID")
deadline = time.time() + 45
last = None
while time.time() < deadline:
    try:
        last = s17.dom("s01-poll", save=False)
        h = s17.health(last)
        if h.get("State") == "RUNNING" and h.get("PID") not in (None, "", "—", prev_pid):
            break
    except Exception:
        pass
    time.sleep(0.4)
start_elapsed = round(time.time() - tstart, 2)
after_start, st2 = snap("s01-03-reconnect", "S01-03")
start_line = s17.health_line(st2)
off3 = s17.log_size()
ev["steps"].append({
    "step": "S01-03 click Start / Reconnect Daemon (real mouse) and read back",
    "click": click_start, "elapsed_s": start_elapsed,
    "health": after_start["health"], "health_line": start_line,
    "screenshot": after_start["screenshot"],
    "log_offset_before": off2,
    "log_lines": s17.log_since(off2)[:20],
    "prev_pid": prev_pid,
})

# --- step 4: OS process table + publication cross-check ---------------------
time.sleep(0.6)
ev["procs_after_start"] = s17.maestro_procs()
ev["tasklist_after_start"] = s17.tasklist_all()
ev["publication_after_start"] = s17.publication()
ev["publication_after_start_redacted"] = s17.redact(ev["publication_after_start"].get("doc"))

# --- step 5: Build & Runtime -> Invoke system.getStatus ---------------------
off4 = s17.log_size()
click_invoke = s17.click("Invoke system.getStatus", wait=0.8)
after_invoke, st3 = snap("s01-04-raw", None)
raw_text = s17.raw_json_text(st3)
raw = s17.raw_json(st3)
shot_raw = s17.shot("S01-04")
ev["steps"].append({
    "step": "S01-04 click Invoke system.getStatus and compare raw JSON to Daemon Health",
    "click": click_invoke, "screenshot": shot_raw,
    "build_rows": s17.build_rows(st3),
    "raw_response_text": raw_text,
    "raw_json": raw,
    "log_lines": s17.log_since(off4)[:10],
})

# --- step 6: verbatim comparison --------------------------------------------
health_now = s17.health(st3)
raw_map = {
    "Instance ID": "instance_id",
    "PID": "pid",
    "Parent PID": "parent_pid",
    "State": "daemon_state",
    "Reason": "reason",
    "Heartbeat Seq": "heartbeat_seq",
    "Heartbeat At": "heartbeat_at",
    "Started At": "started_at",
    "Uptime (ms)": "uptime_ms",
    "Correlation ID": "correlation_id",
}
compare = []
for label, key in raw_map.items():
    shown = (health_now.get(label) or "").strip()
    rawv = raw.get(key) if isinstance(raw, dict) else None
    compare.append({
        "field": label, "ui": shown, "raw_key": key, "raw": rawv,
        "equal": shown == ("" if rawv is None else str(rawv)),
    })
ev["ui_vs_raw"] = compare

# --- step 7: publication + OS truth ----------------------------------------
pub = ev["publication_after_start"].get("doc") or {}
os_procs = [p for p in ev["procs_after_start"] if p["exe"].lower() == "maestro-desktop.exe"]
os_check = {
    "ui_pid": health_now.get("PID"),
    "ui_instance_id": health_now.get("Instance ID"),
    "ui_parent_pid": health_now.get("Parent PID"),
    "os_pids": [p["pid"] for p in os_procs],
    "pub_pid": pub.get("pid"),
    "pub_instance_id": pub.get("instance_id"),
    "pub_heartbeat_seq": pub.get("heartbeat_seq"),
    "pid_matches_os": str(pub.get("pid")) in [str(p["pid"]) for p in os_procs],
    "ui_pid_equals_pub_pid": str(health_now.get("PID")) == str(pub.get("pid")),
    "ui_instance_equals_pub_instance": health_now.get("Instance ID") == pub.get("instance_id"),
}
ev["os_publication_check"] = os_check

ev["ended_utc"] = s17.utc()
with open(OUT, "w", encoding="utf-8") as fh:
    json.dump(ev, fh, ensure_ascii=False, indent=1)

print(json.dumps({
    "out": OUT,
    "initial": ev["steps"][0]["health"],
    "after_refresh_cid": after_refresh["health"].get("Correlation ID"),
    "after_reconnect": after_start["health"],
    "compare_ok": all(c["equal"] for c in compare),
    "os_check": os_check,
}, ensure_ascii=False, indent=1))
