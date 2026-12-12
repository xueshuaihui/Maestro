#!/usr/bin/env python3
"""Sanitize the captured client/daemon logs and reconcile the GUI correlation ids.

The runtime token is never copied into evidence: it is replaced by [REDACTED]
before any file is written, and the scan below proves the sanitized set holds no
credential-shaped string.
"""
import json
import pathlib
import re

EVID = pathlib.Path(__file__).resolve().parent.parent
LOGS = EVID / "logs"

TOKEN_KV = re.compile(r'("token"\s*:\s*")[^"]+(")')
TOKEN_LOOSE = re.compile(r"(token[=:]\s*)([0-9a-fA-F]{8,})")
HEX32 = re.compile(r"\b[0-9a-f]{32}\b")


def sanitize(text):
    text = TOKEN_KV.sub(r"\1[REDACTED]\2", text)
    text = TOKEN_LOOSE.sub(r"\1[REDACTED]", text)
    text = HEX32.sub("[REDACTED-HEX32]", text)
    return text


pairs = [("client-stdout.raw.log", "client-stdout.sanitized.log"),
         ("client-stderr.raw.log", "client-stderr.sanitized.log")]
counts = {}
for src, dst in pairs:
    raw = (LOGS / src).read_text(errors="replace")
    (LOGS / dst).write_text(sanitize(raw))
    counts[src] = len(raw.splitlines())

# Daemon lines are the "[maestro-daemon]" lines the daemon wrote to the client's
# stdout (it is spawned by the GUI with inherited stdio).
daemon = [l for l in (LOGS / "client-stdout.raw.log").read_text(errors="replace").splitlines()
          if l.startswith("[maestro-daemon]")]
(LOGS / "daemon-stdout.sanitized.log").write_text(sanitize("\n".join(daemon) + "\n"))
counts["daemon-lines"] = len(daemon)

# cid reconciliation: every cid the GUI showed must exist in the client log.
steps = [json.loads(l) for l in (LOGS / "scenario-steps.ndjson").read_text().splitlines() if l]
client_log = (LOGS / "client-stdout.sanitized.log").read_text(errors="replace")
rec = []
for st in steps:
    cid = re.search(r"cid=([\w-]+)", st.get("actual", "") or "")
    cid = cid.group(1) if cid else None
    rec.append({"step_id": st["step_id"], "result": st["result"], "cid": cid,
                "in_client_log": bool(cid and cid in client_log)})
(LOGS / "cid-reconciliation.json").write_text(json.dumps(rec, indent=2))

# Deterministic secret scan over the evidence directory text files.
RULES = {
    "runtime_token_kv": re.compile(r'"?token"?\s*[:=]\s*"(?!\[REDACTED\])[^"]{8,}"'),
    "bearer": re.compile(r"(?i)bearer\s+[A-Za-z0-9._-]{10,}"),
    "private_key": re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
    "password_kv": re.compile(r"(?i)(password|passwd|api[_-]?key|secret)\s*[:=]\s*\S{6,}"),
    "hex32_credential": re.compile(r"\b[0-9a-f]{32}\b"),
}
ALLOW = {"1feeadbefcd1af78eba30815867dd653ef63acc9"}
hits = []
for p in sorted(EVID.rglob("*")):
    if not p.is_file() or p.suffix in (".png", ".png.tmp"):
        continue
    text = p.read_text(errors="replace")
    for name, rx in RULES.items():
        for m in rx.finditer(text):
            token = m.group(0)
            if any(a in token for a in ALLOW):
                continue
            hits.append({"file": str(p.relative_to(EVID)), "rule": name, "match": token[:40]})
scan = {"total_hits": len(hits), "verdict": "PASS" if not hits else "FAIL", "hits": hits[:50],
        "files_scanned": sum(1 for p in EVID.rglob('*') if p.is_file() and p.suffix != ".png")}
(LOGS / "secret-scan.json").write_text(json.dumps(scan, indent=2))
print(json.dumps({"counts": counts, "scan": scan["verdict"], "hits": len(hits),
                  "files": scan["files_scanned"]}, indent=2))
print("steps", len(rec), "missing_cid", [r for r in rec if not r["in_client_log"]][:5])
