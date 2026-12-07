"""Cross-check UI correlation ids against the captured Rust stdout log."""

import io
import json
import os
import re

from uia_common import LOG_DIR

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOG = os.path.join(LOG_DIR, "client-stdout.log")
OUT = os.path.join(LOG_DIR, "correlation-reconciliation.txt")


def load(name):
    with io.open(os.path.join(LOG_DIR, name), encoding="utf-8") as handle:
        return json.load(handle)


def read_log():
    with io.open(LOG, encoding="utf-8", errors="replace") as handle:
        return handle.readlines()


def find(lines, needle):
    return [(index + 1, line.rstrip("\n")) for index, line in enumerate(lines) if needle in line]


def main():
    lines = read_log()
    status = load("scenario03-results.json")
    states = load("scenario02-results.json")
    status_cid = status["get_status"]["correlation_id"]
    error_cid = states["error"]["fields"]["correlation_id"]
    probe_cid = (states["error"]["fields"]["message"] or "").split(": ")[-1]

    out = []
    out.append("captured_utc=unknown")
    out.append("log_file=%s" % LOG)
    out.append("log_lines=%d" % len(lines))
    out.append("")
    out.append("[1] scenario03 system.getStatus correlation_id=%s" % status_cid)
    matches = find(lines, status_cid)
    out.append("matches=%d" % len(matches))
    for number, line in matches:
        out.append("  log:%d %s" % (number, line))
    out.append("ui_daemon_state=%s ui_active_runs=%s" % (status["get_status"]["daemon_state"], status["get_status"]["active_runs"]))
    out.append("")
    out.append("[2] scenario02 error panel correlation_id=%s" % error_cid)
    matches = find(lines, error_cid)
    out.append("matches=%d" % len(matches))
    for number, line in matches:
        out.append("  log:%d %s" % (number, line))
    out.append("")
    out.append("[3] scenario02 error probe argument cid=%s" % probe_cid)
    matches = find(lines, probe_cid)
    out.append("matches=%d" % len(matches))
    out.append("")
    out.append("[4] any Rust-side error log lines (outcome=error):")
    error_lines = find(lines, "outcome=error")
    out.append("count=%d" % len(error_lines))
    for number, line in error_lines:
        out.append("  log:%d %s" % (number, line))
    out.append("")
    out.append("[5] every log line (sanitized view):")
    for index, line in enumerate(lines):
        out.append("  log:%d %s" % (index + 1, line.rstrip("\n")))
    out.append("")
    secret_hits = [pattern for pattern in ("secret", "token", "password", "api_key") if re.search(pattern, "".join(lines), re.I)]
    out.append("secret_pattern_hits=%s" % (secret_hits or "none"))
    out.append("CONCLUSION_status_cid_match=%s" % (len(find(lines, status_cid)) == 1))
    out.append("CONCLUSION_error_cid_match=%s" % (len(find(lines, error_cid)) > 0))
    out.append("CONCLUSION_rust_error_log_present=%s" % (len(error_lines) > 0))

    with io.open(OUT, "w", encoding="utf-8") as handle:
        handle.write("\n".join(out) + "\n")
    print("\n".join(out[:24]))
    print("written=%s" % OUT)


if __name__ == "__main__":
    main()
