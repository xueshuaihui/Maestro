"""CLIENT-TASK-I1.1-017-03 (AC-03): contract 1.6.0 formalised SystemStatus.

Frozen steps: S03-01 Build & Runtime identity -> invoke real system.getStatus and
verify the nine formal fields + the six pre-existing fields -> S03-02 Daemon
Health block vs raw JSON -> auxiliary-only python schema audit.
"""
import json
import os
import subprocess
import sys
import time

import s17

OUT = os.path.join(s17.SCEN_DIR, "s03.json")
ev = {"scenario": "CLIENT-TASK-I1.1-017-03", "started_utc": s17.utc(), "steps": []}

NINE = {
    "instance_id": str,
    "pid": int,
    "parent_pid": int,
    "heartbeat_seq": int,
    "heartbeat_at": str,
    "started_at": str,
    "uptime_ms": int,
    "reason": str,
    "scan_state": str,
}
OLD = ["daemon_state", "db_state", "active_runs", "scan_state", "correlation_id", "build"]

st = s17.dom("s03-00-before")
build = s17.build_rows(st)
if (build.get("Version Contract") or "").strip() in ("", "pending"):
    click_v = s17.click("Invoke system.getVersion", wait=1.2)
    st = s17.dom("s03-00b-version")
    build = s17.build_rows(st)
    ev["extra_action_get_version"] = {"click": click_v, "build_rows": build}

ev["steps"].append({
    "step": "S03-01 record Build & Runtime identity verbatim",
    "at_utc": s17.utc(), "build_rows": build,
    "view": s17.focus_section("Build & Runtime"), "screenshot": s17.shot("S03-01"),
})

off = s17.log_size()
click_invoke = s17.click("Invoke system.getStatus", wait=0.9)
st2 = s17.dom("s03-02-raw")
raw_text = s17.raw_json_text(st2)
raw = s17.raw_json(st2)
build2 = s17.build_rows(st2)
health2 = s17.health(st2)

fields = {}
for key, typ in NINE.items():
    present = isinstance(raw, dict) and key in raw
    val = raw.get(key) if present else None
    fields[key] = {"present": present, "value": val,
                   "type": type(val).__name__ if present else None,
                   "type_ok": present and isinstance(val, typ)}

old_fields = {}
for key in OLD:
    present = isinstance(raw, dict) and key in raw
    val = raw.get(key) if present else None
    old_fields[key] = {"present": present, "value": val, "type": type(val).__name__}

health_vs_raw = []
for label, key in [("Instance ID", "instance_id"), ("PID", "pid"), ("Parent PID", "parent_pid"),
                   ("State", "daemon_state"), ("DB State", "db_state"), ("Reason", "reason"),
                   ("Heartbeat Seq", "heartbeat_seq"), ("Heartbeat At", "heartbeat_at"),
                   ("Started At", "started_at"), ("Uptime (ms)", "uptime_ms"),
                   ("Correlation ID", "correlation_id")]:
    ui_val = (health2.get(label) or "").strip()
    raw_val = raw.get(key) if isinstance(raw, dict) else None
    health_vs_raw.append({"field": label, "ui": ui_val, "raw": raw_val,
                          "equal": ui_val == ("" if raw_val is None else str(raw_val))})

ev["steps"].append({
    "step": "S03-02 invoke real system.getStatus, verify nine formal + six existing fields",
    "click": click_invoke, "at_utc": s17.utc(),
    "build_rows_after": build2, "raw_response_text": raw_text, "raw_json": raw,
    "nine_fields": fields, "existing_fields": old_fields,
    "daemon_health_vs_raw": health_vs_raw,
    "view": s17.focus_health(), "screenshot": s17.shot("S03-02"),
    "log_lines": s17.log_since(off)[:6],
})

# --- auxiliary-only schema audit on this head checkout ---------------------
audit = {"auxiliary_only": True,
         "note": "python schema read is supporting evidence only; the GUI "
                 "system.getStatus round trip above is the acceptance evidence",
         "cwd": os.getcwd(), "at_utc": s17.utc()}
code = r'''
import json
d = json.load(open("contracts/ipc.schema.json", encoding="utf-8"))
ss = d.get("$defs", {}).get("SystemStatus", {})
print(json.dumps({
  "title": d.get("title"),
  "schema_id": d.get("$id"),
  "system_status_properties": sorted(ss.get("properties", {}).keys()),
  "required": sorted(ss.get("required", [])),
  "top_level": sorted(d.keys()),
}, indent=1))
'''
repo = r"C:\Users\xuesh\.maestro\worktrees\w-client-017"
r = subprocess.run([sys.executable, "-c", code], cwd=repo, capture_output=True, text=True)
try:
    audit["schema"] = json.loads(r.stdout)
except Exception:
    audit["schema"] = {"stdout": r.stdout[-2000:], "stderr": r.stderr[-2000:]}
audit["schema"]["exit_code"] = r.returncode
NINE_KEYS = sorted(NINE.keys())
got = audit["schema"].get("system_status_properties") or []
audit["title_is_1_6_0"] = str(audit["schema"].get("title")) == "1.6.0"
audit["nine_keys_present"] = all(k in got for k in NINE_KEYS)
audit["old_keys_present"] = all(k in got for k in OLD)
audit["extra_keys"] = [k for k in got if k not in NINE_KEYS and k not in OLD]
s17.save_json("logs/schema-audit-03.json", audit)

ev["schema_audit"] = audit
ev["ended_utc"] = s17.utc()
with open(OUT, "w", encoding="utf-8") as fh:
    json.dump(ev, fh, ensure_ascii=False, indent=1)

print(json.dumps({
    "build_rows": build2,
    "nine_ok": all(v["present"] and v["type_ok"] for v in fields.values()),
    "nine": {k: (v["value"], v["type"]) for k, v in fields.items()},
    "old_ok": all(v["present"] for v in old_fields.values()),
    "old_missing": [k for k, v in old_fields.items() if not v["present"]],
    "health_vs_raw_ok": all(x["equal"] for x in health_vs_raw),
    "schema_title": audit["schema"].get("title"),
    "schema_nine_ok": audit["nine_keys_present"], "schema_old_ok": audit["old_keys_present"],
    "schema_extra": audit["extra_keys"],
}, ensure_ascii=False, indent=1))
