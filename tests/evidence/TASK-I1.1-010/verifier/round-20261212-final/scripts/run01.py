#!/usr/bin/env python3
"""Frozen scenario CLIENT-TASK-I1.1-010-01 (AC-01), real GUI only."""
import json
import pathlib
import sys
import time

import gcx

EVID = gcx.EVID
LOGS = EVID / "logs"
S = "CLIENT-TASK-I1.1-010-01"
HEAD = "7b77d065072bee130e697e4e49b378cf4a2db9e2"


def load(label):
    return json.loads((LOGS / ("snapshot-" + label + ".json")).read_text())


def cid(s):
    return (s["daemon_health"].get("Correlation ID"), (s["last_ipc_response"] or {}).get("correlation_id"))


def rec(step_id, action, expected, s, shot, ok, extra=""):
    return gcx.step(S, step_id, action, expected, s, shot, ok, extra)


def wait_state(target, label_prefix, timeout=12):
    end = time.time() + timeout
    s = None
    while time.time() < end:
        time.sleep(0.8)
        s = gcx.snapshot(label_prefix + "-poll")
        if (s["daemon_health"].get("State") == target and
                (s["build_runtime"].get("Commit") == HEAD)):
            return s
    return s or gcx.snapshot(label_prefix + "-timeout")


# Step 01-01 was already executed: AXPress Dev / Diagnostics, screenshot and GUI identity.
s = load("S010-01-01-build-runtime")
br = s["build_runtime"]
pre_ok = (br.get("Commit") == HEAD and br.get("Contract Version") == "1.6.0"
          and br.get("Data Source") == "TAURI_IPC_REAL" and br.get("Mock Mode") == "DISABLED")
rec("S010-01-01", "AXPress Dev / Diagnostics; read GUI Build & Runtime",
    "Commit==PR head, Contract Version 1.6.0, TAURI_IPC_REAL, Mock Mode DISABLED",
    s, EVID / "screenshots/S010-01-01.png", pre_ok,
    "Build ID=%s baseline log lines=%s" % (br.get("Build ID"), s["log_line_counts"].get("client-stdout.raw.log")))
if not pre_ok:
    print("PRECONDITION_FAIL")
    sys.exit(1)

# Precondition: start the real --daemon from the GUI before the frozen UI steps.
gcx.press("Start / Reconnect Daemon")
s0 = wait_state("RUNNING", "S010-01-00-precondition")
procs = gcx.daemon_procs()
ok0 = (s0["daemon_health"].get("State") == "RUNNING" and len(procs) == 1
       and str(s0["daemon_health"].get("PID")) == str(procs[0]["pid"]))
rec("S010-01-00", "AXPress Start / Reconnect Daemon (frozen precondition)",
    "real --daemon RUNNING; exactly one OS daemon; UI PID equals OS PID",
    s0, None, ok0, "os_procs=%r" % procs)

# Step 01-02: Invoke system.getStatus; one cid must be identical in Daemon Health and raw JSON.
gcx.press("Invoke system.getStatus")
time.sleep(1.2)
s = gcx.snapshot("S010-01-02-getstatus")
shot02 = gcx.shot("S010-01-02")
ui_cid, ipc_cid = cid(s)
ok02 = (ui_cid == ipc_cid and isinstance(ui_cid, str) and ui_cid.startswith("cid-")
        and bool(s["daemon_health"].get("Causation ID"))
        and s["daemon_health"].get("Log Schema") == "maestro.log/1.6.0")
rec("S010-01-02", "AXPress Invoke system.getStatus; read Daemon Health CID and Last IPC response",
    "same unique cid in Daemon Health and raw IPC JSON; causation_id and log_schema present",
    s, shot02, ok02,
    "ui_cid=%s ipc_cid=%s cause=%s" % (ui_cid, ipc_cid, s["daemon_health"].get("Causation ID")))

# Step 01-03: Refresh Health then Start / Reconnect Daemon; each yields a fresh cid and real instance.
gcx.press("Refresh Health")
time.sleep(1.2)
s_ref = gcx.snapshot("S010-01-03-refresh")
shot_ref = gcx.shot("S010-01-03-refresh")
rec("S010-01-03-refresh", "AXPress Refresh Health",
    "fresh cid; UI cid equals raw IPC cid; RUNNING with one real daemon",
    s_ref, shot_ref,
    cid(s_ref)[0] != cid(s)[0] and cid(s_ref)[0] == cid(s_ref)[1]
    and s["daemon_health"].get("State") == "RUNNING" and len(gcx.daemon_procs()) == 1,
    "ui_cid=%s ipc_cid=%s iid=%s pid=%s" % (
        cid(s_ref)[0], cid(s_ref)[1], s["daemon_health"].get("Instance ID"), s["daemon_health"].get("PID")))

gcx.press("Start / Reconnect Daemon")
s = wait_state("RUNNING", "S010-01-03-reconnect")
shot03 = gcx.screenshot if False else gcx.shot("S010-01-03")
procs = gcx.daemon_procs()
ok03 = (s["daemon_health"].get("State") == "RUNNING" and len(procs) == 1
        and str(s["daemon_health"].get("PID")) == str(procs[0]["pid"])
        and cid(s)[0] == cid(s)[1] and cid(s)[0] not in (ui_cid, cid(s_ref)[0])
        and s["daemon_health"].get("Instance ID") != s_ref["daemon_health"].get("Instance ID"))
rec("S010-01-03-reconnect", "AXPress Start / Reconnect Daemon",
    "new cid/iid/PID; RUNNING; UI PID equals sole OS daemon PID; UI cid equals raw IPC cid",
    s, shot03, ok03, "ui_cid=%s ipc_cid=%s os_procs=%r" % (cid(s)[0], cid(s)[1], procs))

# Step 01-04: sanitize and reconcile the cids from real GUI operations.
rc = __import__("subprocess").run([sys.executable, str(EVID / "scripts/sanitize_and_reconcile.py")],
                                 capture_output=True, text=True)
gcx.note("sanitize_and_reconcile rc=%s out=%s err=%s" % (rc.returncode, rc.stdout.strip(), rc.stderr.strip()))
audit = json.loads((LOGS / "cid-reconciliation.json").read_text())
observed = [ui_cid, cid(s_ref)[0], cid(s)[0]]
by_cid = {x["cid"]: x for x in audit["cids"]}
checks = {}
for c in observed:
    x = by_cid.get(c, {})
    checks[c] = {
        "ui": c in by_cid,
        "client_stdout_hits": x.get("client_stdout_hit_count", 0),
        "daemon_stdout_hits": x.get("daemon_stdout_hit_count", 0),
        "causation_in_client_stdout": x.get("causation_in_client_stdout", False),
        "causation_in_daemon_stdout": x.get("causation_in_daemon_stdout", False),
    }
ok04 = all(v["ui"] and v["client_stdout_hits"] > 0 and v["daemon_stdout_hits"] > 0
           and v["causation_in_client_stdout"] and v["causation_in_daemon_stdout"]
           for v in checks.values())
rec("S010-01-04", "Sanitize client/daemon stdout and reconcile every GUI-operation cid",
    "each cid appears in UI, raw IPC JSON, client stdout and daemon stdout with matching causation_id; no token",
    s, gcx.shot("S010-01-04"), ok04, "checks=%r" % checks)
if not ok04:
    print("CID_RECONCILIATION_FAIL", json.dumps(checks, ensure_ascii=False))

# Cleanup via GUI.
gcx.press("Shutdown Daemon")
time.sleep(1.5)
s = gcx.snapshot("S010-01-cleanup")
procs = gcx.daemon_procs()
stopped = (s["daemon_health"].get("State") == "STOPPED"
           and (s["publication"].get("redacted") or {}).get("stopped") is True
           and len(procs) == 0)
gcx.note("scenario 01 cleanup os_procs=%r" % procs)
rec("S010-01-cleanup", "AXPress Shutdown Daemon (frozen cleanup)",
    "STOPPED; publication stopped=true; no orphan --daemon for this client",
    s, None, stopped, "os_procs=%r" % procs)
print("SCENARIO01_DONE ok02=%s ok03=%s ok04=%s cleanup=%s" % (ok02, ok03, ok04, stopped))
