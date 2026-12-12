"""Correlation-id reconciliation for the TASK-I1.1-017 client verification round.

Every correlation id the verifier read off the rendered UI (Daemon Health
"Correlation ID", "Shutdown Correlation ID", and the raw system.getStatus JSON
"correlation_id") is matched against the sanitized client+daemon stdout.

Per cid it records how many [maestro-desktop] lines and how many [maestro-daemon]
lines carry that cid and whether their outcomes agree. A system.getStatus cid
legitimately produces TWO daemon lines (the supervisor's probe_instance call and
the status call both use the bridge cid); a shutdown cid produces one.
"""
import json
import os
import re

import s17

CID_RE = re.compile(r"(cid-[0-9a-f]{8,}-[0-9a-f]+)")


def load(path):
    with open(os.path.join(s17.SCEN_DIR, path), encoding="utf-8") as fh:
        return json.load(fh)


def ui_cids_s01(d):
    out = {}
    for st in d["steps"]:
        h = st.get("health") or {}
        c = h.get("Correlation ID")
        if c:
            out.setdefault(c, []).append("Daemon Health Correlation ID (%s) state=%s"
                                         % (st["step"][:12], h.get("State")))
    raw = d["steps"][3].get("raw_json") or {}
    if raw.get("correlation_id"):
        out.setdefault(raw["correlation_id"], []).append(
            "raw system.getStatus correlation_id state=%s" % raw.get("daemon_state"))
    return out


def ui_cids_s02(d):
    out = {}
    for st in d["steps"]:
        c = st.get("shutdown_correlation_id")
        if c:
            out.setdefault(c, []).append("Shutdown Correlation ID (%s) %s"
                                         % (st["step"][:12], st.get("shutdown_result")))
        h = st.get("health") or {}
        if h.get("Correlation ID"):
            out.setdefault(h["Correlation ID"], []).append(
                "health cid state=%s" % h.get("State"))
        if h.get("Shutdown Correlation ID") and h["Shutdown Correlation ID"] != "—":
            out.setdefault(h["Shutdown Correlation ID"], []).append("health shutdown cid")
    return out


def ui_cids_s03(d):
    out = {}
    for st in d["steps"]:
        h = st.get("health") or {}
        if h.get("Correlation ID"):
            out.setdefault(h["Correlation ID"], []).append(
                "health cid state=%s" % h.get("State"))
    raw = d["steps"][1].get("raw_json") or {}
    if raw.get("correlation_id"):
        out.setdefault(raw["correlation_id"], []).append(
            "raw system.getStatus correlation_id state=%s" % raw.get("daemon_state"))
    return out


def main():
    lines = s17.log_all()
    desktop, daemon = {}, {}
    for ln in lines:
        m = CID_RE.search(ln)
        if not m:
            continue
        cid = m.group(1)
        if ln.startswith("[maestro-desktop]"):
            desktop.setdefault(cid, []).append(ln)
        elif ln.startswith("[maestro-daemon]"):
            daemon.setdefault(cid, []).append(ln)

    summary = {"generated_at_utc": s17.utc(), "log_lines_total": len(lines),
               "desktop_cid_lines": sum(len(v) for v in desktop.values()),
               "daemon_cid_lines": sum(len(v) for v in daemon.values()),
               "distinct_cids": len(set(desktop) | set(daemon)), "scenarios": {}}

    for tag, loader in (("01", load("s01.json")), ("02", load("s02.json")), ("03", load("s03.json"))):
        fn = {"01": ui_cids_s01, "02": ui_cids_s02, "03": ui_cids_s03}[tag]
        cids = fn(loader)
        rows = []
        for cid, where in cids.items():
            d_lines = desktop.get(cid, [])
            a_lines = daemon.get(cid, [])
            d_outcomes = sorted({re.search(r"outcome=(\w+)", l).group(1)
                                 for l in d_lines if re.search(r"outcome=(\w+)", l)})
            a_outcomes = sorted({re.search(r"outcome=(\w+)", l).group(1)
                                 for l in a_lines if re.search(r"outcome=(\w+)", l)})
            tag_txt = " ".join(str(x) for x in where)
            is_shutdown = "Shutdown Correlation ID" in tag_txt or "shutdown cid" in tag_txt
            if is_shutdown:
                # a graceful shutdown only produces a daemon line when a live
                # daemon accepted it; ALREADY_STOPPED has no process left to log
                expected = 1 if ("STOPPED" in tag_txt
                                 and "ALREADY_STOPPED" not in tag_txt) else 0
            else:
                expected = 2 if "state=RUNNING" in tag_txt else 0
            rows.append({
                "cid": cid, "ui_fields": where,
                "desktop_lines": len(d_lines), "desktop_outcomes": d_outcomes,
                "daemon_lines": len(a_lines), "daemon_outcomes": a_outcomes,
                "daemon_lines_expected": expected,
                "desktop_exactly_one": len(d_lines) == 1,
                "daemon_side_present": len(a_lines) >= 1,
                "daemon_matches_expectation": len(a_lines) == expected,
                "outcomes_agree": bool((not a_lines) or d_outcomes == a_outcomes
                                       or (d_lines and a_lines
                                           and (set(d_outcomes) & set(a_outcomes)))),
                "desktop_sample": d_lines[:1], "daemon_sample": a_lines[:1],
            })
        payload = {"scenario": "CLIENT-TASK-I1.1-017-%s" % tag,
                   "note": "system.getStatus reaches the daemon twice per cid "
                           "(supervisor probe_instance + status); a getStatus taken "
                           "while the publication is STOPPED never reaches a daemon, "
                           "so 0 daemon lines is the correct expectation there",
                   "ui_cids": len(rows),
                   "desktop_exactly_one_all": all(r["desktop_exactly_one"] for r in rows),
                   "daemon_side_present_all": all(r["daemon_side_present"] for r in rows),
                   "daemon_matches_expectation_all": all(r["daemon_matches_expectation"]
                                                         for r in rows),
                   "rows": rows}
        s17.save_json("logs/log-audit-%s.json" % tag, payload)
        summary["scenarios"][tag] = {
            "ui_cids": len(rows),
            "desktop_exactly_one_all": payload["desktop_exactly_one_all"],
            "daemon_matches_expectation_all": payload["daemon_matches_expectation_all"],
            "cids": [r["cid"] for r in rows],
        }

    s17.save_json("logs/final-audit-summary.json", summary)
    print(json.dumps(summary, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
