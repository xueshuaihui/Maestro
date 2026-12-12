#!/usr/bin/env python3
"""Frozen scenario CLIENT-TASK-I1.1-010-02 (AC-02), real GUI only."""
import json
import pathlib
import subprocess
import sys
import time

import gcx

EVID = gcx.EVID
LOGS = EVID / "logs"
SCRIPTS = EVID / "scripts"
S = "CLIENT-TASK-I1.1-010-02"
HEAD = "7b77d065072bee130e697e4e49b378cf4a2db9e2"


def rec(step_id, action, expected, s, shot, ok, extra=""):
    return gcx.step(S, step_id, action, expected, s, shot, ok, extra)


def wait_state(target, prefix, timeout=12):
    end = time.time() + timeout
    s = None
    while time.time() < end:
        time.sleep(0.8)
        s = gcx.snapshot(prefix + "-poll")
        if s["daemon_health"].get("State") == target:
            return s
    return s or gcx.snapshot(prefix + "-timeout")


def press_retry(title, timeout=8):
    end = time.time() + timeout
    last = None
    while time.time() < end:
        last = gcx.press(title)
        if last.returncode == 0:
            return last
        time.sleep(0.5)
    return last


def py(script, *args):
    r = subprocess.run([sys.executable, str(SCRIPTS / script), *map(str, args)],
                       capture_output=True, text=True)
    gcx.note("%s rc=%s out=%s err=%s" % (script, r.returncode, r.stdout.strip(), r.stderr.strip()))
    if r.returncode != 0:
        raise RuntimeError("%s failed: %s" % (script, r.stderr))
    return r.stdout.strip()


# Preconditions: same client, same head, real daemon RUNNING.
gcx.press("Start / Reconnect Daemon")
s = wait_state("RUNNING", "S010-02-precondition")
procs = gcx.daemon_procs()
pre_ok = (s["build_runtime"].get("Commit") == HEAD and
          s["build_runtime"].get("Mock Mode") == "DISABLED" and
          s["daemon_health"].get("State") == "RUNNING" and
          len(procs) == 1 and str(s["daemon_health"].get("PID")) == str(procs[0]["pid"]))
rec("S010-02-00", "AXPress Start / Reconnect Daemon (scenario precondition)",
    "same PR-head client, Mock Mode DISABLED, real daemon RUNNING with matching OS PID",
    s, None, pre_ok, "os_procs=%r" % procs)
if not pre_ok:
    print("SCENARIO02_PRECONDITION_FAIL")
    sys.exit(1)
py("db_probe.py", "before-injection")
gcx.note("runtime token read-only presence checked by secret_scan.py; only [REDACTED] copy archived")

# S010-02-01: Invoke system.getStatus then Refresh Health.
gcx.press("Invoke system.getStatus")
time.sleep(1.0)
gcx.press("Refresh Health")
time.sleep(1.0)
s = gcx.snapshot("S010-02-01")
shot01 = gcx.shot("S010-02-01")
ui_cid = s["daemon_health"].get("Correlation ID")
ipc_cid = (s["last_ipc_response"] or {}).get("correlation_id")
ok01 = (ui_cid == ipc_cid and ui_cid and s["daemon_health"].get("State") == "RUNNING")
rec("S010-02-01", "AXPress Invoke system.getStatus then Refresh Health",
    "fresh cid visible in Daemon Health and raw IPC JSON; RUNNING",
    s, shot01, ok01, "ui_cid=%s ipc_cid=%s" % (ui_cid, ipc_cid))

# S010-02-02: real failure injection against scratch DB via GUI.
press_retry("Inject Failing Migration")
time.sleep(1.2)
armed = gcx.snapshot("S010-02-02-armed")
press_retry("Run Injected Migrate")
end = time.time() + 30
s = None
while time.time() < end:
    time.sleep(0.8)
    s = gcx.snapshot("S010-02-02-run-poll")
    code = s["failure_injection"].get("Last Injection Code")
    if code and code not in ("—", "-", "null"):
        break
s = s or gcx.snapshot("S010-02-02-timeout")
shot02 = gcx.shot("S010-02-02")
code = s["failure_injection"].get("Last Injection Code")
target = s["failure_injection"].get("Target Database")
marker = s["failure_injection"].get("Unstartable Marker")
ok02 = (bool(code) and code not in ("—", "-")
        and isinstance(target, str) and "diagnostics/failure-injection.db" in target
        and isinstance(marker, str) and "diagnostics" in marker)
rec("S010-02-02", "AXPress Inject Failing Migration then Run Injected Migrate",
    "real failure code in Last Injection Code; scratch diagnostics DB target; no main DB",
    s, shot02, ok02, "code=%s target=%s marker=%s armed=%s" % (
        code, target, marker, armed["failure_injection"].get("Injection Armed")))

# S010-02-03: Refresh Injection Status and probe scratch DB read-only.
gcx.press("Refresh Injection Status")
time.sleep(1.2)
s = gcx.snapshot("S010-02-03")
shot03 = gcx.shot("S010-02-03")
probe_out = py("db_probe.py", "after-failure")
probe = json.loads(probe_out.splitlines()[0])
ok03 = (s["failure_injection"].get("Last Injection Code") == code
        and probe.get("scratch_exists") and probe.get("marker_has_code")
        and not probe.get("main_exists"))
rec("S010-02-03", "AXPress Refresh Injection Status; read-only scratch DB probe",
    "failure persists from real scratch DB path; marker contains code; main DB absent/unchanged",
    s, shot03, ok03,
    "probe=%s code=%s" % (json.dumps(probe, ensure_ascii=False), code))

# S010-02-04: export sanitized logs/UI text and run the deterministic scan.
py("sanitize_and_reconcile.py")
py("export_ui_text.py")
scan_out = py("secret_scan.py")
scan = json.loads((LOGS / "secret-scan.json").read_text())
s = gcx.snapshot("S010-02-04-secret-scan")
shot04 = gcx.shot("S010-02-04")
exact_token_hits = [f for f in scan["findings"] if f["rule"] == "R1_exact_runtime_token"]
ok04 = (scan["runtime_token_field_exists"] and scan["total_hits"] == 0
        and scan["verdict"] == "PASS" and not exact_token_hits)
rec("S010-02-04", "Export sanitized client/daemon/host logs and Last IPC response; run secret scan",
    "zero hits for exact runtime token, credential KV, long hex, private key and private reasoning",
    s, shot04, ok04, "scan=%s" % scan_out)

# S010-02-05: restore normal daemon state through the GUI.
gcx.press("Start / Reconnect Daemon")
s = wait_state("RUNNING", "S010-02-05")
shot05 = gcx.shot("S010-02-05")
cid05 = s["daemon_health"].get("Correlation ID")
ok05 = (cid05 == (s["last_ipc_response"] or {}).get("correlation_id")
        and s["daemon_health"].get("State") == "RUNNING"
        and cid05 != ui_cid)
rec("S010-02-05", "AXPress Start / Reconnect Daemon (recovery)",
    "real daemon RUNNING again with fresh reconciled cid",
    s, shot05, ok05, "cid=%s" % cid05)

# Cleanup via GUI and final DB/path check.
gcx.press("Shutdown Daemon")
time.sleep(1.5)
s = gcx.snapshot("S010-02-cleanup")
procs = gcx.daemon_procs()
py("sanitize_and_reconcile.py")
py("export_ui_text.py")
final_scan_out = py("secret_scan.py")
final_scan = json.loads((LOGS / "secret-scan.json").read_text())
final_probe_out = py("db_probe.py", "final")
final_probe = json.loads(final_probe_out.splitlines()[0])
okclean = (s["daemon_health"].get("State") == "STOPPED" and len(procs) == 0
           and not final_probe.get("main_exists")
           and final_scan["total_hits"] == 0)
rec("S010-02-cleanup", "AXPress Shutdown Daemon; final sanitize/scan and DB check",
    "STOPPED, no orphan daemon, main DB untouched, final secret scan zero hits",
    s, None, okclean,
    "os_procs=%r final_scan=%s probe=%s" % (
        procs, final_scan_out, json.dumps(final_probe, ensure_ascii=False)))

print("SCENARIO02_DONE ok01=%s ok02=%s ok03=%s ok04=%s ok05=%s cleanup=%s" % (
    ok01, ok02, ok03, ok04, ok05, okclean))
