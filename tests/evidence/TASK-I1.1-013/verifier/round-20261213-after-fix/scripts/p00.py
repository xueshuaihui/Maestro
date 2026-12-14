#!/usr/bin/env python3
"""P00 preconditions: page render, daemon RUNNING, DB migrated READY 1.4.0."""
import sys
import time

import gx013b as G

# 1. make sure the diagnostics page is fully rendered
G.ensure_page()
s = G.snapshot("P00-page")

# 2. daemon: start / reconnect until RUNNING
state = (s.get("daemon_health") or {}).get("labels", {}).get("State")
if state != "RUNNING":
    G.press("Start / Reconnect Daemon")
    s = G.wait_for(lambda x: (x.get("daemon_health") or {}).get("labels", {}).get("State") == "RUNNING",
                   "P00-daemon", 25)
    state = (s.get("daemon_health") or {}).get("labels", {}).get("State")
G.note("P00 daemon state=%s procs=%s" % (state, [p["pid"] for p in G.daemon_procs()]))

# 3. migrate the (freshly reset) test profile DB through the GUI
db = (s.get("database") or {}).get("labels", {})
G.note("P00 db labels before migrate: %s" % db)
if db.get("DB State") != "READY":
    G.press("Create / Migrate")
    s = G.wait_for(lambda x: (x.get("database") or {}).get("labels", {}).get("DB State") == "READY",
                   "P00-migrate", 25)
    db = (s.get("database") or {}).get("labels", {})
s = G.snapshot("P00-migrate-final")
db = (s.get("database") or {}).get("labels", {})
G.shot("P00-precondition", at_title="Database (diagnostics)")

# 4. inventory the Client Discovery block (precondition UI elements)
d = G.snapshot("P00-discovery-inventory")
ok = (state == "RUNNING" and db.get("DB State") == "READY"
      and d.get("discovery_present")
      and len(d.get("discovery_controls") or []) >= 6
      and len([t for t in (d.get("provider_table_header"), d.get("agent_client_table_header"),
                           d.get("cli_table_header")) if t]) == 3)
print(json.dumps if False else "")
import json
print(json.dumps({
    "daemon_state": state, "db": db,
    "discovery_present": d.get("discovery_present"),
    "controls": d.get("discovery_controls"),
    "radios": list((d.get("discovery_radios") or {}).keys()),
    "inputs": d.get("discovery_inputs"),
    "checkboxes": d.get("discovery_checkboxes"),
    "provider_table_header": d.get("provider_table_header"),
    "agent_client_table_header": d.get("agent_client_table_header"),
    "cli_table_header": d.get("cli_table_header"),
    "counters": d.get("discovery_counters"),
}, ensure_ascii=False, indent=2))
sys.exit(0 if ok else 1)
