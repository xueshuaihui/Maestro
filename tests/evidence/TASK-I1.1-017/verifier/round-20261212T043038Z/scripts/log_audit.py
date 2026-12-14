"""Sanitize captured stdout and audit correlation-id log reconciliation.

Usage: python log_audit.py <raw-log> <sanitized-log> <audit.json> [cid ...]
"""
import json
import re
import sys
import time

SECRET = re.compile(
    r"(?i)\b(token|api[_-]?key|authorization|bearer|secret)([=:\s]+)([^\s,&\"']+)"
)


def main():
    raw_path, out_path, audit_path = sys.argv[1:4]
    cids = sys.argv[4:]
    with open(raw_path, "r", encoding="utf-8", errors="replace") as fh:
        raw_lines = fh.read().splitlines()
    sanitized = []
    redactions = []
    for i, line in enumerate(raw_lines, 1):
        new, n = SECRET.subn(lambda m: f"{m.group(1)}{m.group(2)}[REDACTED]", line)
        if n:
            redactions.append({"line": i, "count": n,
                               "raw_excerpt": line[:160]})
        sanitized.append(new)
    with open(out_path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(sanitized) + "\n")
    audit = {
        "audited_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "raw_log": raw_path,
        "sanitized_log": out_path,
        "line_count": len(sanitized),
        "redaction_count": len(redactions),
        "redactions": redactions,
        "cid_audits": {},
        "shutdown_outcome_ok_lines": [
            {"line": i, "text": line} for i, line in enumerate(sanitized, 1)
            if "command=system.shutdown" in line and "outcome=ok" in line
        ],
        "getstatus_outcome_ok_lines": [
            {"line": i, "text": line} for i, line in enumerate(sanitized, 1)
            if "command=system.getStatus" in line and "outcome=ok" in line
        ],
    }
    for cid in cids:
        audit["cid_audits"][cid] = {
            "all_lines": [
                {"line": i, "text": line} for i, line in enumerate(sanitized, 1)
                if cid in line
            ],
            "getstatus_outcome_ok": [
                {"line": i, "text": line} for i, line in enumerate(sanitized, 1)
                if cid in line and "command=system.getStatus" in line
                and "outcome=ok" in line
            ],
            "desktop_shutdown_outcome_ok": [
                {"line": i, "text": line} for i, line in enumerate(sanitized, 1)
                if cid in line and "[maestro-desktop]" in line
                and "command=system.shutdown" in line and "outcome=ok" in line
            ],
            "daemon_shutdown_outcome_ok": [
                {"line": i, "text": line} for i, line in enumerate(sanitized, 1)
                if cid in line and "[maestro-daemon]" in line
                and "command=system.shutdown" in line and "outcome=ok" in line
            ],
        }
    with open(audit_path, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(audit, fh, ensure_ascii=False, indent=1)
    print(json.dumps({
        "out": audit_path,
        "line_count": len(sanitized),
        "redaction_count": len(redactions),
        "cid_hits": {cid: len(v["all_lines"]) for cid, v in audit["cid_audits"].items()},
        "shutdown_ok_count": len(audit["shutdown_outcome_ok_lines"]),
    }, ensure_ascii=False))


if __name__ == "__main__":
    main()
