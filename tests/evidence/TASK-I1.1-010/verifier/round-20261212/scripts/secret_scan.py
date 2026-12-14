#!/usr/bin/env python3
"""Deterministic secret scan over sanitized client/daemon/host/UI evidence.

The runtime token is read for the exact-match rule but never written. All
reported hit lines are redacted before being archived.
"""
import datetime
import hashlib
import json
import pathlib
import re

EVID = pathlib.Path(__file__).resolve().parent.parent
LOGS = EVID / "logs"
RUNTIME = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop/runtime"
PUB = RUNTIME / "daemon.json"

SCOPE = [
    "client-stdout.sanitized.log",
    "client-stderr.sanitized.log",
    "daemon-stdout.sanitized.log",
    "ui-last-ipc-responses.ndjson",
    "ui-visible-text.txt",
]

raw_pub = PUB.read_bytes() if PUB.exists() else b""
try:
    pub = json.loads(raw_pub)
except Exception:
    pub = {}
TOKEN = pub.get("token", "") if isinstance(pub, dict) else ""
TOKEN_SHA = hashlib.sha256(TOKEN.encode()).hexdigest() if TOKEN else None

redacted_pub = dict(pub) if isinstance(pub, dict) else {}
if "token" in redacted_pub:
    redacted_pub["token"] = "[REDACTED]"
(LOGS / "daemon-json-redacted.txt").write_text(
    "path=%s\nsha256=%s\ntoken_field_exists=%s\ntoken_sha256=%s\ntoken_length=%s\nredacted_json=%s\n" % (
        PUB, hashlib.sha256(raw_pub).hexdigest(), "token" in pub, TOKEN_SHA, len(TOKEN),
        json.dumps(redacted_pub, ensure_ascii=False, sort_keys=True)))

KV_RE = re.compile(r"(?i)\b(token|secret|password|api_key|apikey|credential|authorization|bearer|private_reasoning)\s*[:=]\s*([^\s,;}\]]+)")
HEX_RE = re.compile(r"(?<![0-9A-Za-z])[0-9a-fA-F]{32,}(?![0-9A-Za-z])")
PEM_RE = re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")
PRIVATE_THOUGHT_RE = re.compile(r"(?i)(private[_ ]reasoning|chain[_ ]of[_ ]thought|internal[_ ]monologue)")


def safe_line(line):
    line = line.replace(TOKEN, "[REDACTED]") if TOKEN else line
    line = KV_RE.sub(lambda m: m.group(1) + "=[REDACTED]", line)
    return HEX_RE.sub("[REDACTED_HEX]", line)


HEAD = "008ca114163b5dbe15d274f234ca5e067446c4be"
ALLOWED_HEX = {HEAD.lower(), TOKEN_SHA.lower()} if TOKEN_SHA else {HEAD.lower()}


def hex_credential_positions(s):
    return [m.start() for m in HEX_RE.finditer(s) if m.group(0).lower() not in ALLOWED_HEX]


rules = []
if TOKEN:
    rules.append(("R1_exact_runtime_token", lambda s: [m.start() for m in re.finditer(re.escape(TOKEN), s)]))
rules += [
    ("R2_hex32_or_long_credential", hex_credential_positions),
    ("R3_secret_key_value", lambda s: [
        m.start() for m in KV_RE.finditer(s)
        if m.group(2) not in ("[REDACTED]", "[REDACTED_HEX]", "—", "-")
    ]),
    ("R4_private_key_block", lambda s: [m.start() for m in PEM_RE.finditer(s)]),
    ("R5_private_reasoning_marker", lambda s: [m.start() for m in PRIVATE_THOUGHT_RE.finditer(s)]),
]

report = {
    "scan_id": "SCAN-TASK-I1.1-010-%s" % datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ"),
    "at_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "tested_commit_sha": "008ca114163b5dbe15d274f234ca5e067446c4be",
    "runtime_token_field_exists": "token" in pub,
    "runtime_token_sha256": TOKEN_SHA,
    "runtime_token_length": len(TOKEN),
    "scope": SCOPE,
    "rules": [r[0] for r in rules],
    "hex_rule_allowlist": ["PR head commit SHA (public build identity)", "token SHA-256 digest (not a credential)"],
    "total_hits": 0,
    "findings": [],
    "verdict": "PASS",
}
for name in SCOPE:
    p = LOGS / name
    lines = p.read_text(errors="replace").splitlines() if p.exists() else []
    for rule_name, matcher in rules:
        for i, line in enumerate(lines, 1):
            hits = matcher(line)
            if hits:
                report["total_hits"] += len(hits)
                report["findings"].append({
                    "file": "logs/" + name, "line": i, "rule": rule_name,
                    "hit_count": len(hits), "redacted_line": safe_line(line)[:400],
                })

if report["total_hits"]:
    report["verdict"] = "FAIL"

(LOGS / "secret-scan.json").write_text(json.dumps(report, ensure_ascii=False, indent=2))
lines = [
    "scan_id=%s" % report["scan_id"],
    "at_utc=%s" % report["at_utc"],
    "tested_commit_sha=%s" % report["tested_commit_sha"],
    "runtime_token_field_exists=%s" % report["runtime_token_field_exists"],
    "runtime_token_sha256=%s" % report["runtime_token_sha256"],
    "scope=%s" % ", ".join("logs/" + x for x in SCOPE),
    "rules=%s" % ", ".join(report["rules"]),
    "total_hits=%d" % report["total_hits"],
    "verdict=%s" % report["verdict"],
]
for f in report["findings"]:
    lines.append("HIT %s:%s rule=%s count=%s line=%s" % (
        f["file"], f["line"], f["rule"], f["hit_count"], f["redacted_line"]))
(LOGS / "secret-scan.txt").write_text("\n".join(lines) + "\n")
print("total_hits=%d verdict=%s scope=%d rules=%d" % (
    report["total_hits"], report["verdict"], len(SCOPE), len(rules)))
