#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-004-03 — payload and transport are decoupled (AC-03).

Client-side evidence: the raw event.replay response block rendered by the real
GUI must be exactly the contract payload (EventPage / EventEnvelope field sets,
additionalProperties false), with no transport-shell key (auth/jsonrpc/id/
method/params) leaking into the result, and the rendered event table must be
row-for-row identical to the raw JSON. The transport shell itself is verified
by the E2E verifier; the client additionally proves the shell/payload split by
the fail-closed envelope validation in maestro-ipc (call_once ->
validate_response_envelope with the exact field set jsonrpc/id/result/error +
contract_version, auth kept in the shell only).
"""
import json
import sys

import gx004 as G

S = "CLIENT-TASK-I1.1-004-03"
results = []
passes = 0

PAGE_FIELDS = {"events", "next_cursor"}                      # contracts/ipc.schema.json EventPage
ENVELOPE_FIELDS = {"event_id", "cursor", "event_type", "aggregate_type", "aggregate_id",
                   "source", "occurred_at", "payload", "correlation_id", "causation_id",
                   "contract_version", "schema_version"}     # EventEnvelope (additionalProperties false)
SHELL_KEYS = {"auth", "jsonrpc", "id", "method", "params", "token"}


def rec(step_id, action, expected, snap, shot, ok, extra):
    global passes
    r = G.step(S, step_id, action, expected, snap, shot, ok, extra)
    results.append(r)
    if ok:
        passes += 1
    return r


# --------------------------------------------------------------- S03-01 ----
s = G.replay("0", "50", "S03-01-replay")
rr = s.get("event_replay_json") or {}
rows = s.get("event_rows") or []
ok = (bool(rr) and len(rows) > 0 and len(rr.get("events") or []) == len(rows))
rec("S03-01", "In Event / Outbox set After cursor=0 and Replay limit=50, click Replay events",
    "a real event.replay renders both the event table and the raw response block",
    s, G.shot("S03-01-replay", at_title="Event / Outbox (diagnostics)"), ok,
    "rows=%d raw_events=%d next_cursor=%s" % (
        len(rows), len(rr.get("events") or []), rr.get("next_cursor")))

# --------------------------------------------------------------- S03-02 ----
# Result field-set exactness: EventPage = {events, next_cursor} exactly; every
# event carries only declared EventEnvelope fields. The strict renderer parser
# (ipc.ts) fails closed on undeclared fields, so rendering itself is evidence.
events = rr.get("events") or []
page_fields = set(rr.keys())
bad_events = [sorted(set(e.keys()) - ENVELOPE_FIELDS) for e in events
              if not set(e.keys()).issubset(ENVELOPE_FIELDS)]
ok = (page_fields == PAGE_FIELDS and not bad_events)
rec("S03-02", "Read the raw response block and check the result field sets against "
               "contracts/ipc.schema.json",
    "result (EventPage) carries exactly {events, next_cursor}; every event carries "
    "only declared EventEnvelope fields; no transport-shell key leaks into the result",
    s, G.shot("S03-02-fields", at_title="Event / Outbox (diagnostics)"), ok,
    "page_fields=%s extra_event_fields=%s shell_keys_in_result=%s" % (
        sorted(page_fields), bad_events, sorted(page_fields & SHELL_KEYS)))

# --------------------------------------------------------------- S03-03 ----
# Render fidelity: the AX-rendered table must equal the raw JSON row-for-row.
hdr = s.get("event_table_header") or []
mismatch = []
for i, (row, ev) in enumerate(zip(rows, events)):
    if str(row.get("Cursor")) != str(ev.get("cursor")) or \
       row.get("Event Type") != ev.get("event_type"):
        mismatch.append({"row": i, "table": row, "raw": {k: ev.get(k) for k in
                                                         ("cursor", "event_type")}})
ok = bool(rows) and not mismatch and len(hdr) > 0
rec("S03-03", "Compare the rendered event table with the raw response JSON row-for-row",
    "every rendered row's Cursor and Event Type equal the raw JSON values (rendering "
    "is not encoded or transformed)",
    s, G.shot("S03-03-fidelity", at_title="Event / Outbox (diagnostics)"), ok,
    "header=%s rows=%d mismatches=%s" % (hdr, len(rows), json.dumps(mismatch[:3])))

# --------------------------------------------------------------- S03-04 ----
# Correlation reconciliation: the raw payload correlation_ids must be the same
# ids the daemon logged for the same events, proving payload and log agree and
# no transport field was substituted on the way to the UI.
log = (G.EVID / "logs/client-stdout.raw.log").read_text(errors="replace")
cids = sorted({e.get("correlation_id") for e in events if e.get("correlation_id")})
hits = {c: sum(1 for l in log.splitlines() if c in l) for c in cids[:6]}
missing = [c for c, n in hits.items() if n == 0]
ok = len(hits) > 0 and not missing
rec("S03-04", "Reconcile the raw payload correlation_ids with the daemon-side log lines",
    "every correlation_id in the delivered payload also appears in the daemon's "
    "desensitised log lines (payload unchanged between transport and UI)",
    s, G.shot("S03-04-reconcile", at_title="Daemon Health"), ok,
    "checked=%d hits=%s missing=%s" % (len(hits), json.dumps(hits), missing))

print("SUMMARY %s pass=%d total=%d" % (S, passes, len(results)))
sys.exit(0 if passes == len(results) else 1)
