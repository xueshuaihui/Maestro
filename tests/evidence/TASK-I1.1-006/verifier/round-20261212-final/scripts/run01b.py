#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-006-01 / S01-06b — full Next-Cursor sweep from cursor 0.

The first S01-06 assertion demanded a non-empty page after the already-current
tail cursor (n3 = 1967) and therefore failed on an exhausted log; that was a
mis-specified criterion, not a client defect. This script performs the actual
frozen paging action: start at 0 and follow Next Cursor until a page comes back
empty, then check monotonicity, disjointness and per-page bounds.
"""
import json
import sys

import gx006 as G

S = "CLIENT-TASK-I1.1-006-01"
G.ensure_page()


def cursors(snap):
    return [int(r["Cursor"]) for r in (snap.get("event_rows") or []) if r.get("Cursor", "").isdigit()]


after = 0
pages, shots = [], []
last_snap = None
for i in range(6):
    s = G.replay(str(after), label="S01-06b-page%d" % (i + 1))
    last_snap = s
    ev = s["event_outbox"]
    cur = cursors(s)
    nxt = ev.get("Next Cursor")
    pages.append({"after": after, "cursors": cur, "next_cursor": nxt,
                  "result": ev.get("Last Replay Result"), "timestamp_utc": s["timestamp_utc"],
                  "ts": s["timestamp_utc"]})
    if i < 2:
        shots.append(str(G.shot("S01-06b-page%d" % (i + 1))))
    if not cur:
        break
    if nxt is None or not str(nxt).isdigit():
        break
    after = int(nxt)

body = [p for p in pages if p["cursors"]]
tail_empty = bool(pages) and not pages[-1]["cursors"]

flat = [c for p in body for c in p["cursors"]]
strict = all(flat[i] < flat[i + 1] for i in range(len(flat) - 1))
disjoint = len(set(flat)) == len(flat)
bounds = all(len(p["cursors"]) <= 50 for p in body)
starts = all(p["cursors"][0] > p["after"] for p in body)
next_matches = all(p["next_cursor"] == str(p["cursors"][-1]) for p in body)
covering = all(p["next_cursor"].isdigit() and
               (idx + 1 >= len(body) or int(body[idx + 1]["after"]) == int(p["next_cursor"]))
               for idx, p in enumerate(body))
no_error = all("IPC_ERROR" not in (p["result"] or "") and "state=FAILED" not in (p["result"] or "")
               for p in pages)

ok = bool(body) and tail_empty and strict and disjoint and bounds and starts and next_matches \
    and covering and no_error

rec = G.step(S, "S01-06b", "Replay events from After cursor=0 and follow Next Cursor until empty",
             "every page > its after, strictly increasing, pages disjoint, next_cursor advances, "
             "terminates with an empty page", last_snap, G.shot("S01-06b-final"),
             ok, "pages=%r" % pages)
print(json.dumps({"pages": pages, "strict": strict, "disjoint": disjoint, "bounds": bounds,
                  "starts": starts, "next_matches": next_matches, "covering": covering,
                  "tail_empty": tail_empty, "no_error": no_error, "events_seen": len(flat)},
                 ensure_ascii=False))
sys.exit(0 if ok else 1)
