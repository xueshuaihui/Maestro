#!/usr/bin/env python3
"""Preflight: GUI identity, real daemon, DB create/migrate, audit-only snapshots.

No scenario verdict is produced here; this only prepares the frozen
preconditions of CLIENT-TASK-I1.1-006-01/02/03 through the real GUI.
"""
import json
import sys
import time

import gx006 as G

S = "PREFLIGHT"
HEAD = "1feeadbefcd1af78eba30815867dd653ef63acc9"

# 1) GUI identity
s = G.snapshot("P00-build-runtime")
br = s["build_runtime"]
ok = (br.get("Commit") == HEAD and br.get("Contract Version") == "1.6.0"
      and br.get("Data Source") == "TAURI_IPC_REAL" and br.get("Mock Mode") == "DISABLED")
G.step(S, "P-01", "AXPress Dev / Diagnostics; read Build & Runtime",
       "Commit==PR head, 1.6.0, TAURI_IPC_REAL, DISABLED", s,
       G.shot("P00-build-runtime", focus="Build & Runtime"), ok,
       "build_id=%s app=%s version=%s" % (br.get("Build ID"), br.get("App"), br.get("Version")))

# 2) real daemon
G.press("Start / Reconnect Daemon")
s = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "P01-start")
procs = s["os_daemon_processes"]
ok = (s["daemon_health"].get("State") == "RUNNING" and len(procs) == 1
      and str(s["daemon_health"].get("PID")) == str(procs[0]["pid"]))
G.step(S, "P-02", "AXPress Start / Reconnect Daemon",
       "real --daemon RUNNING; one OS daemon; UI PID == OS PID", s,
       G.shot("P01-daemon-running", focus="Daemon Health"), ok, "os=%r" % procs)

# 3) database create/migrate through the diagnostics section
G.press("Refresh DB Status")
time.sleep(1.0)
G.press("Create / Migrate")
s = G.wait_for(lambda x: x["daemon_health"].get("DB State") == "READY"
               and x["database"].get("Schema Version") == "1.4.0", "P02-migrate", timeout=40)
db = s["database"]
ok = db.get("Schema Version") == "1.4.0" and db.get("DB State") == "READY"
G.step(S, "P-03", "AXPress Refresh DB Status; AXPress Create / Migrate",
       "Schema Version 1.4.0; DB State READY", s,
       G.shot("P02-db-ready", focus="Database (diagnostics)"), ok,
       "schema=%s file=%s state=%s" % (db.get("Schema Version"), db.get("Database File"),
                                       db.get("DB State")))

# 4) event section must exist and expose the frozen controls
s = G.snapshot("P03-event-section")
ev = s["event_outbox"]
ok = all(k in ev for k in ("Event Cursor", "Last Append Outcome", "Next Cursor", "Outbox Rows"))
ok = ok and s["event_table_header"] == ["Cursor", "Event ID", "Event Type", "Correlation ID",
                                       "Occurred At"]
ok = ok and s["outbox_table_header"] == ["Outbox ID", "Action", "State", "Attempts",
                                         "Lease Owner Present", "Delivered At"]
G.step(S, "P-04", "Scroll to Event / Outbox (diagnostics); read controls and table headers",
       "After cursor / Replay limit / Replay events; event + outbox tables present", s,
       G.shot("P03-event-section", focus="Event / Outbox (diagnostics)"), ok,
       "event_header=%r outbox_header=%r" % (s["event_table_header"], s["outbox_table_header"]))

print("PREFLIGHT", "OK" if ok else "NOT_OK")
sys.exit(0 if ok else 1)
