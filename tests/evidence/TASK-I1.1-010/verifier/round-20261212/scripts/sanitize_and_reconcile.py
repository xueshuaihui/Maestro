#!/usr/bin/env python3
"""Create sanitized client/daemon/host logs and reconcile observed cids.

This script only reads evidence and runtime publication metadata. It never
writes a plaintext token: the token value is used in memory and replaced.
"""
import hashlib
import json
import pathlib
import re

EVID = pathlib.Path(__file__).resolve().parent.parent
LOGS = EVID / "logs"
RUNTIME = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop/runtime"
TOKEN = ""
try:
    TOKEN = json.loads((RUNTIME / "daemon.json").read_text()).get("token", "")
except Exception:
    pass

KV_RE = re.compile(r"(?i)\b(token|secret|password|api_key|credential|authorization|bearer|private_reasoning)=([^\s,;]+)")
HEX32_RE = re.compile(r"(?<![0-9A-Za-z])[0-9a-fA-F]{32}(?![0-9A-Za-z])")


def sanitize(text):
    text = text.replace(TOKEN, "[REDACTED]") if TOKEN else text
    text = KV_RE.sub(lambda m: m.group(1) + "=[REDACTED]", text)
    text = HEX32_RE.sub("[REDACTED_HEX]", text)
    return text


def read_lines(name):
    p = LOGS / name
    return p.read_text(errors="replace").splitlines() if p.exists() else []


def write(name, lines):
    (LOGS / name).write_text("\n".join(sanitize(x) for x in lines) + ("\n" if lines else ""))


client = read_lines("client-stdout.raw.log")
client_err = read_lines("client-stderr.raw.log")
daemon = [ln for ln in client if ln.startswith("[maestro-daemon]")]
write("client-stdout.sanitized.log", client)
write("client-stderr.sanitized.log", client_err)
write("daemon-stdout.sanitized.log", daemon)


def ui_cids():
    out = {}
    for p in sorted(LOGS.glob("snapshot-*.json")):
        try:
            s = json.loads(p.read_text())
        except Exception:
            continue
        label = s.get("label", p.stem)
        dh = s.get("daemon_health") or {}
        ipc = s.get("last_ipc_response") or {}
        db = s.get("database") or {}
        inj = s.get("failure_injection") or {}
        entries = [
            ("daemon_health.correlation_id", dh.get("Correlation ID")),
            ("daemon_health.shutdown_correlation_id", dh.get("Shutdown Correlation ID")),
            ("last_ipc_response.correlation_id", ipc.get("correlation_id")),
            ("database.correlation_id", db.get("Correlation ID")),
            ("database.result_correlation_id", db.get("Result Correlation ID")),
        ]
        for where, cid in entries:
            if isinstance(cid, str) and cid.startswith("cid-"):
                rec = out.setdefault(cid, {
                    "first_seen": {"snapshot": p.name, "where": where, "at": s.get("timestamp_utc")},
                    "ui_observations": [],
                    "daemon_state": dh.get("State"),
                    "causation_id": dh.get("Causation ID") or ipc.get("causation_id"),
                    "log_schema": dh.get("Log Schema") or ipc.get("log_schema"),
                })
                rec["ui_observations"].append({"snapshot": p.name, "where": where, "at": s.get("timestamp_utc")})
                if dh.get("State") == "RUNNING":
                    rec["daemon_state"] = "RUNNING"
    return out


def line_hits(cid, lines):
    return [{"line": i + 1, "text": sanitize(ln)} for i, ln in enumerate(lines) if cid in ln]


cids = ui_cids()
audit = {
    "token_sha256": hashlib.sha256(TOKEN.encode()).hexdigest() if TOKEN else None,
    "token_length": len(TOKEN),
    "client_stdout_lines": len(client),
    "daemon_stdout_lines": len(daemon),
    "client_stderr_lines": len(client_err),
    "cids": [],
}
for cid, meta in sorted(cids.items(), key=lambda kv: kv[1]["first_seen"]["at"]):
    ch = line_hits(cid, client)
    dh = line_hits(cid, daemon)
    cause = meta.get("causation_id") or ""
    cause_re = re.compile(r"causation_id=([^\s]+)")
    client_causes = sorted({m.group(1) for h in ch for m in cause_re.finditer(h["text"])})
    daemon_causes = sorted({m.group(1) for h in dh for m in cause_re.finditer(h["text"])})
    entry = dict(meta)
    entry.update({
        "cid": cid,
        "client_stdout_hits": ch,
        "daemon_stdout_hits": dh,
        "client_stdout_hit_count": len(ch),
        "daemon_stdout_hit_count": len(dh),
        "causation_ids_in_client_stdout": client_causes,
        "causation_ids_in_daemon_stdout": daemon_causes,
        "causation_stable_across_logs": bool(client_causes) and client_causes == daemon_causes,
        "causation_in_client_stdout": bool(cause) and any(cause in h["text"] for h in ch),
        "causation_in_daemon_stdout": bool(cause) and any(cause in h["text"] for h in dh),
    })
    audit["cids"].append(entry)

(LOGS / "cid-reconciliation.json").write_text(json.dumps(audit, ensure_ascii=False, indent=2))
print("sanitized client_lines=%d daemon_lines=%d cids=%d" % (len(client), len(daemon), len(cids)))
