"""Sanitize the captured client+daemon stdout and assert it carries no secrets."""
import json
import os
import re

import s17

RAW = s17.LOG_PATH
OUT = os.path.join(s17.LOG_DIR, "client-stdout.sanitized.log")

SECRET_WORDS = ["token=", "secret", "password", "api_key", "apikey", "authorization",
                "bearer", "private_key", "access_key"]
HEX32 = re.compile(r"\b[0-9a-f]{32,}\b")
CID = re.compile(r"cid-[0-9a-f]{8,}-[0-9a-f]+")

lines = open(RAW, "rb").read().decode("utf-8", "replace").splitlines()
hits = {w: 0 for w in SECRET_WORDS}
redactions = 0
out_lines = []
for ln in lines:
    new = ln
    for w in SECRET_WORDS:
        if w in ln.lower():
            hits[w] += 1
    for m in HEX32.finditer(ln):
        # a bare 32+ hex run outside a cid/instance id is treated as a token
        span = m.group(0)
        before = ln[max(0, m.start() - 5):m.start()]
        if before.endswith("cid-") or before.endswith("inst-"):
            continue
        new = new.replace(span, "[REDACTED]")
        redactions += 1
    out_lines.append(new)

with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
    fh.write("\n".join(out_lines) + "\n")

report = {
    "captured_at_utc": s17.utc(),
    "raw_path": RAW,
    "sanitized_path": OUT,
    "raw_lines": len(lines),
    "sanitized_lines": len(out_lines),
    "secret_word_hits": hits,
    "secret_word_hits_total": sum(hits.values()),
    "hex_token_redactions": redactions,
    "distinct_cids_in_log": len({m for ln in lines for m in CID.findall(ln)}),
    "verdict_no_secret_terms": sum(hits.values()) == 0,
}
s17.save_json("logs/sanitize-report.json", report)
print(json.dumps(report, indent=1))
