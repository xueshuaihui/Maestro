#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-004-02 — unauthorised connections are rejected (AC-02).

Real-GUI broken-token path. The daemon rewrites daemon.json with its real
in-memory token on every heartbeat beat, so a bare token overwrite is racy:
each attempt writes a wrong-token publication (all other fields, freshness
included, kept from the last real beat, only updated_at_ms refreshed) and
immediately drives the real GUI call, which reads the file inside the 3 s
freshness window. The live daemon (serving with the real token) then rejects
the frame with IPC_UNAUTHORIZED. If the daemon heartbeat wins the race the
publication self-heals and the attempt is simply repeated — each attempt is a
real GUI action. No file/dir attribute is ever changed, so the daemon stays
healthy and recovery is the plain GUI flow.
"""
import hashlib
import json
import os
import pathlib
import sys
import time

import gx004 as G

S = "CLIENT-TASK-I1.1-004-02"
results = []
passes = 0
RUNTIME_FILE = G.RUNTIME / "runtime/daemon.json"
# Byte-exact backup kept OUTSIDE the evidence tree so no credential material
# ever enters the evidence artifacts; the recorded sha256 proves it exists.
BACKUP = pathlib.Path("/tmp/maestro-004-daemon.json.backup")
FAKE_TOKEN = "004-verifier-wrong-token"  # deliberately not token-shaped


def rec(step_id, action, expected, snap, shot, ok, extra):
    global passes
    r = G.step(S, step_id, action, expected, snap, shot, ok, extra)
    results.append(r)
    if ok:
        passes += 1
    return r


def health(snap):
    return (snap.get("daemon_health") or {}).get("labels", {})


def log_text():
    return (G.EVID / "logs/client-stdout.raw.log").read_text(errors="replace")


def sha(b):
    return hashlib.sha256(b).hexdigest()


def corrupt_once(real_obj):
    """Write the wrong-token publication with refreshed freshness, then let the
    caller hit the GUI immediately (inside the 3 s freshness window)."""
    obj = dict(real_obj)
    obj["token"] = FAKE_TOKEN
    obj["updated_at_ms"] = int(time.time() * 1000)
    RUNTIME_FILE.write_text(json.dumps(obj, indent=2) + "\n")


def event_errors(snap):
    return [t for t in ((snap.get("event_outbox") or {}).get("texts") or [])
            if "IPC_UNAUTHORIZED" in t]


# --------------------------------------------------------------- S02-01 ----
s = G.snapshot("S02-01-baseline")
lab = health(s)
real = RUNTIME_FILE.read_bytes()
BACKUP.write_bytes(real)
real_obj = json.loads(real)
ok = (lab.get("State") == "RUNNING" and BACKUP.exists()
      and real_obj.get("token") and real_obj.get("port")
      and real_obj.get("instance_id") == lab.get("Instance ID"))
rec("S02-01", "Read Daemon Health baseline (RUNNING) and back up the real daemon.json",
    "State=RUNNING and a byte-exact backup of the real publication exists outside "
    "the evidence tree (credential material never enters the evidence artifacts)",
    s, G.shot("S02-01-baseline", at_title="Daemon Health"), ok,
    "state=%s instance=%s file_sha256_pre=%s backup_bytes=%d" % (
        lab.get("State"), lab.get("Instance ID"), sha(real), BACKUP.stat().st_size))

# --------------------------------------------------------------- S02-02 ----
corrupt_once(real_obj)
ok_now = RUNTIME_FILE.read_bytes() != real
time.sleep(3.0)
healed = RUNTIME_FILE.read_bytes() == real
s = G.snapshot("S02-02-corrupted")
pub = s.get("publication") or {}
ok = (pub.get("exists") and pub["redacted"].get("token") == "[REDACTED]"
      and pub["redacted"].get("instance_id") == real_obj.get("instance_id"))
rec("S02-02", "Write a wrong-token daemon.json (manual broken-token fixture; original "
               "byte-exact backup held) and observe the daemon heartbeat publication",
    "the publication on disk carries the wrong token for the same live instance; "
    "the daemon heartbeat rewrites it back with the real token (self-healing "
    "publication observed: healed=%s), which is why each GUI attempt below "
    "re-applies the fixture" % healed,
    s, G.shot("S02-02-corrupted", at_title="Daemon Health"), ok,
    "write_applied=%s healed_after_3s=%s dir_mode=%o" % (
        ok_now, healed, os.stat(RUNTIME_FILE.parent).st_mode & 0o777))

# --------------------------------------------------------------- S02-03 ----
# Race-window attempts: corrupt + immediately drive the real GUI call.
G.scrollfind("Replay events")
G.setinput("Replay limit", "10")
G.setinput("After cursor", "0")
attempts = 0
s = None
event_error = []
for _ in range(8):
    attempts += 1
    corrupt_once(real_obj)
    G.press("Replay events")
    time.sleep(1.6)
    s = G.snapshot("S02-03-degraded")
    event_error = event_errors(s)
    if event_error:
        break
G.press("Refresh Health")
time.sleep(1.6)
s2 = G.snapshot("S02-03-degraded-health")
lab = health(s2)
# The daemon self-heals the publication within one heartbeat beat, so the
# degraded health observation gets its own race-window attempts.
health_attempts = 0
if not (lab.get("State") in ("DISCONNECTED", "STOPPED")):
    for _ in range(8):
        health_attempts += 1
        corrupt_once(real_obj)
        G.press("Refresh Health")
        time.sleep(1.2)
        s2 = G.snapshot("S02-03-degraded-health")
        lab = health(s2)
        if lab.get("State") in ("DISCONNECTED", "STOPPED"):
            break
ok = (len(event_error) > 0
      and lab.get("State") in ("DISCONNECTED", "STOPPED")
      and lab.get("Reason") not in (None, "—", "ok"))
rec("S02-03", "Corrupt the token and immediately drive the real GUI (Replay events, then "
               "Refresh Health) inside the freshness window",
    "the client's unauthorised command is rejected: Event / Outbox shows the AUTH-class "
    "error code IPC_UNAUTHORIZED and Daemon Health degrades (DISCONNECTED with a non-ok reason)",
    s2, G.shot("S02-03-degraded", at_title="Daemon Health"), ok,
    "attempts=%d health_attempts=%d event_error=%s health=%s" % (
        attempts, health_attempts, event_error[:2], json.dumps(lab, ensure_ascii=False)))

# --------------------------------------------------------------- S02-04 ----
log = log_text()
real_token = real_obj.get("token", "")
unauth_lines = [l for l in log.splitlines() if "IPC_UNAUTHORIZED" in l]
leak_real = real_token in log
leak_fake = FAKE_TOKEN in log
ok = len(unauth_lines) > 0 and not leak_real and not leak_fake
rec("S02-04", "Check the host/daemon log for the unauthorized rejection and token echo",
    "IPC_UNAUTHORIZED appears in log lines; neither the real token nor the fake "
    "token is echoed anywhere",
    s2, G.shot("S02-04-logcheck", at_title="Daemon Health"), ok,
    "unauth_lines=%d sample=%s leak_real=%s leak_fake=%s" % (
        len(unauth_lines), unauth_lines[0][:220] if unauth_lines else "",
        leak_real, leak_fake))

# --------------------------------------------------------------- S02-05 ----
# The daemon heartbeat has already rewritten the real token back (self-healing
# publication); the recovery flow is the plain GUI flow.
RUNTIME_FILE.write_bytes(real)  # guarantee the exact original bytes
G.press("Refresh Health")
s = G.wait_for(lambda x: health(x).get("State") == "RUNNING"
               and health(x).get("DB State") == "READY", "S02-05-recovered", 30)
s2 = G.replay("0", "10", "S02-05-replay-ok")
events = ((s2.get("event_replay_json") or {}).get("events") or [])
lab = health(s2)
ok = (lab.get("State") == "RUNNING" and lab.get("DB State") == "READY"
      and len(events) > 0)
rec("S02-05", "Restore the original daemon.json bytes, GUI Refresh Health, then Replay events again",
    "the client reconnects (RUNNING/READY) and a real event.replay returns rows again "
    "(IPC fully usable after the recovery flow)",
    s2, G.shot("S02-05-recovered", at_title="Daemon Health"), ok,
    "health=%s replay_events=%d file_sha_final_matches_backup=%s" % (
        json.dumps(lab, ensure_ascii=False), len(events),
        RUNTIME_FILE.read_bytes() == BACKUP.read_bytes()))

print("SUMMARY %s pass=%d total=%d attempts=%d" % (S, passes, len(results), attempts))
sys.exit(0 if passes == len(results) else 1)
