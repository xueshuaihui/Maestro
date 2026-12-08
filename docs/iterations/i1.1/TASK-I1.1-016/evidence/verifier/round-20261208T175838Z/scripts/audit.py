"""Sanitize the captured client stdout and reconcile correlation ids.

Usage: python audit.py <spec.json> <audit-out.json>
spec = {"raw_log": ..., "sanitized_log": ..., "checks": [{"cid":..., "method":..., "outcome":...}, ...]}
"""
import json
import os
import re
import sys
import time

SECRET = re.compile(r"(?i)\b(token|api[_-]?key|authorization|bearer|secret)([=:\s]+)([^\s,&\"']+)")


def main():
    spec_path, out_path = sys.argv[1:3]
    spec = json.load(open(spec_path, "r", encoding="utf-8"))
    raw_path = spec["raw_log"]
    san_path = spec["sanitized_log"]
    with open(raw_path, "r", encoding="utf-8", errors="replace") as fh:
        raw_lines = fh.read().splitlines()
    sanitized = []
    redactions = []
    for i, line in enumerate(raw_lines, 1):
        new, n = SECRET.subn(lambda m: f"{m.group(1)}{m.group(2)}[REDACTED]", line)
        if n:
            redactions.append({"line": i, "count": n, "excerpt": line[:160]})
        sanitized.append(new)
    with open(san_path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(sanitized) + "\n")

    results = []
    ok_all = True
    for check in spec["checks"]:
        cid = check["cid"]
        method = check["method"]
        outcome = check.get("outcome")
        desktop_outcome = check.get("desktop_outcome", outcome)
        hits = [{"line": i, "text": line} for i, line in enumerate(sanitized, 1) if cid in line]
        daemon = [h for h in hits if "[maestro-daemon]" in h["text"] and f"command={method}" in h["text"]]
        desktop = [h for h in hits if "[maestro-desktop]" in h["text"] and f"command={method}" in h["text"]]

        def outcome_ok(h, wanted):
            if wanted is None:
                return True
            return f"outcome={wanted}" in h["text"]

        daemon_ok = bool(daemon) and outcome_ok(daemon[0], outcome)
        desktop_ok = bool(desktop) and outcome_ok(desktop[0], desktop_outcome)
        passed = len(daemon) == 1 and len(desktop) == 1 and daemon_ok and desktop_ok
        ok_all = ok_all and passed
        results.append({
            "cid": cid, "method": method,
            "expected_daemon_outcome": outcome,
            "expected_desktop_outcome": desktop_outcome,
            "daemon_lines": daemon, "desktop_lines": desktop,
            "daemon_count": len(daemon), "desktop_count": len(desktop),
            "daemon_outcome_matches": daemon_ok,
            "desktop_outcome_matches": desktop_ok,
            "pass": passed,
        })
    payload = {
        "audited_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "raw_log": raw_path,
        "sanitized_log": san_path,
        "line_count": len(sanitized),
        "redaction_count": len(redactions),
        "redactions": redactions,
        "checks": results,
        "all_pass": ok_all,
    }
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(json.dumps({
        "out": out_path, "line_count": len(sanitized),
        "redaction_count": len(redactions), "all_pass": ok_all,
        "failed": [r["cid"] for r in results if not r["pass"]],
    }, ensure_ascii=False))
    return 0 if ok_all else 2


if __name__ == "__main__":
    sys.exit(main())
