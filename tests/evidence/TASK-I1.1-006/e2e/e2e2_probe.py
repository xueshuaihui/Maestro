#!/usr/bin/env python3
"""G-E2E (OS/host) verifier for TASK-I1.1-006 at PR #93 head 16928d44.

Drives the REAL release binary `maestro-desktop --daemon` over its authenticated
loopback JSON-RPC transport, and proves every claim from the REAL SQLite file with
the `sqlite3` CLI. No repo source is modified; every artefact lands under
tests/evidence/TASK-I1.1-006/e2e/.

Six checks:
  V1 cursor monotonicity + event dedupe (DB-level)
  V2 outbox enqueue/lease + tick-only dispatch (quiet period, one step per tick)
  V3 SIGKILL -> reclaim exactly once -> dispatch_unknown, attempts=1, one event
  V4 bounded replay (1000 -> 50, truthful next_cursor; 0/-1/1001/missing/extra)
  V5 graceful shutdown: no orphan, no drain, no lock leak (+ ALREADY_STOPPED via
     the desktop supervisor live test, run separately)
  V6 serialized event.replay payload carries no null for omitted optionals
"""
import fcntl
import hashlib
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import time

REPO = "/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-006"
BIN = os.path.join(REPO, "src-tauri/desktop/target/release/maestro-desktop")
EVID = os.path.join(REPO, "tests/evidence/TASK-I1.1-006/e2e")
RUN = os.environ.get("E2E_RUN", os.path.join(EVID, "run-20261212"))
LOGS = os.path.join(RUN, "logs")
SQLD = os.path.join(RUN, "sqlite3")
STATE = os.path.join(RUN, "state")

RESULTS = []
NOTES = []


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def log(msg):
    line = f"{now()} {msg}"
    print(line, flush=True)
    with open(os.path.join(LOGS, "probe.log"), "a") as fh:
        fh.write(line + "\n")


def record(check, item, expected, actual, ok):
    RESULTS.append(
        {
            "check": check,
            "item": item,
            "expected": expected,
            "actual": actual,
            "verdict": "PASS" if ok else "FAIL",
        }
    )
    log(f"{check}/{item} {'PASS' if ok else 'FAIL'} actual={actual}")


def save_json(name, value):
    path = os.path.join(STATE, name)
    with open(path, "w") as fh:
        json.dump(value, fh, indent=2, sort_keys=True)
    return path


def sq(db, sql, tag=None):
    """Run one statement through the real sqlite3 CLI; log the raw output."""
    proc = subprocess.run(
        ["sqlite3", "-cmd", ".timeout 4000", "-cmd", ".mode list", "-cmd", ".separator |", db, sql],
        capture_output=True,
        text=True,
    )
    if tag:
        with open(os.path.join(SQLD, f"{tag}.txt"), "w") as fh:
            fh.write(f"$ sqlite3 {db}\n{sql}\n--- rc={proc.returncode}\n{proc.stdout}{proc.stderr}")
    if proc.returncode != 0:
        raise RuntimeError(f"sqlite3 failed ({proc.returncode}): {proc.stderr}")
    return proc.stdout


def sq_rows(db, sql, tag=None):
    out = sq(db, sql, tag)
    return [line.split("|") for line in out.splitlines() if line != ""]


def sq_one(db, sql, tag=None):
    out = sq(db, sql, tag).strip()
    return out


class Daemon:
    def __init__(self, tag, root, session):
        self.tag = tag
        self.root = root
        self.rt = os.path.join(root, "runtime")
        self.dbdir = os.path.join(root, "data")
        self.session = session
        self.proc = None
        self.pub = None
        self.logpath = os.path.join(LOGS, f"daemon-{tag}.log")

    def start(self, timeout=10.0):
        os.makedirs(self.rt, exist_ok=True)
        os.makedirs(self.dbdir, exist_ok=True)
        out = open(self.logpath, "ab")
        self.proc = subprocess.Popen(
            [
                BIN,
                "--daemon",
                "--runtime-dir",
                self.rt,
                "--parent-pid",
                str(os.getpid()),
                "--session-id",
                self.session,
                "--db-dir",
                self.dbdir,
            ],
            stdin=subprocess.PIPE,
            stdout=out,
            stderr=subprocess.STDOUT,
        )
        deadline = time.time() + timeout
        while time.time() < deadline:
            pub = self.read_pub()
            if pub and pub.get("pid") == self.proc.pid and int(pub.get("port", 0)) > 0:
                self.pub = pub
                log(f"daemon[{self.tag}] started pid={self.proc.pid} instance={pub['instance_id']} port={pub['port']}")
                return pub
            time.sleep(0.03)
        raise RuntimeError(f"daemon[{self.tag}] did not publish")

    def read_pub(self):
        try:
            with open(os.path.join(self.rt, "daemon.json")) as fh:
                return json.load(fh)
        except (FileNotFoundError, json.JSONDecodeError):
            return None

    def call(self, method, params, cid, timeout=15.0):
        frame = {"auth": self.pub["token"], "request": {"jsonrpc": "2.0", "id": cid, "method": method, "params": params}}
        blob = (json.dumps(frame) + "\n").encode()
        deadline = time.time() + timeout
        while True:
            try:
                sock = socket.create_connection(("127.0.0.1", int(self.pub["port"])), timeout=timeout)
                break
            except OSError:
                if time.time() > deadline:
                    raise
                time.sleep(0.03)
        with sock:
            sock.sendall(blob)
            buf = b""
            while b"\n" not in buf:
                chunk = sock.recv(65536)
                if not chunk:
                    break
                buf += chunk
        reply = json.loads(buf.decode().splitlines()[0])
        resp = reply["response"]
        entry = {
            "ts": now(),
            "daemon": self.tag,
            "cid": cid,
            "method": method,
            "params": params,
            "ok": "result" in resp,
            "code": resp.get("error", {}).get("code"),
            "message": resp.get("error", {}).get("message"),
        }
        with open(os.path.join(LOGS, "requests.ndjson"), "a") as fh:
            fh.write(json.dumps(entry, sort_keys=True) + "\n")
        return resp

    def tick(self, cid):
        resp = self.call("system.getStatus", {}, cid)
        if "error" in resp:
            raise RuntimeError(f"getStatus failed: {resp['error']}")
        return resp["result"]

    def wait_exit(self, timeout=8.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            code = self.proc.poll()
            if code is not None:
                log(f"daemon[{self.tag}] exited code={code}")
                return code
            time.sleep(0.02)
        raise RuntimeError(f"daemon[{self.tag}] did not exit")

    def stop_graceful(self, key):
        resp = self.call("system.shutdown", {"mode": "graceful", "idempotency_key": key}, f"cid-006-g-e2e-sd-{key[-12:]}")
        return resp

    def kill9(self):
        os.kill(self.proc.pid, signal.SIGKILL)

    def alive(self):
        if self.proc is None:
            return False
        return self.proc.poll() is None


def lock_probe(rt):
    """Try the same exclusive flock the daemon takes; report ACQUIRED/HELD."""
    path = os.path.join(rt, "daemon.lock")
    if not os.path.exists(path):
        return "ABSENT"
    with open(path, "rb") as fh:
        try:
            fcntl.flock(fh.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            fcntl.flock(fh.fileno(), fcntl.LOCK_UN)
            return "ACQUIRED"
        except OSError as exc:
            return f"HELD({exc.errno})"


def pid_alive(pid):
    """`ps` is blocked in this sandbox (EPERM), so liveness is kill(pid, 0)."""
    proc = subprocess.run(["/bin/kill", "-0", str(pid)], capture_output=True, text=True)
    return proc.returncode == 0


def pgrep(pattern):
    proc = subprocess.run(["pgrep", "-fl", pattern], capture_output=True, text=True)
    return [line for line in proc.stdout.splitlines() if line.strip()]


def dbpath(root):
    return os.path.join(root, "data", "maestro.db")


def health_db_counts(db):
    counts = {}
    for state in ["pending", "processing", "delivered", "dispatch_unknown", "retry_wait", "dead_letter", "cancelled"]:
        counts[state] = int(sq_one(db, f"SELECT count(*) FROM outbox WHERE state='{state}';") or 0)
    counts["events"] = int(sq_one(db, "SELECT count(*) FROM events;") or 0)
    counts["unknown_events"] = int(
        sq_one(db, "SELECT count(*) FROM events WHERE event_type='outbox.dispatch.unknown';") or 0
    )
    counts["health_events"] = int(
        sq_one(db, "SELECT count(*) FROM events WHERE event_type='daemon.health.changed';") or 0
    )
    counts["outbox_rows"] = int(sq_one(db, "SELECT count(*) FROM outbox;") or 0)
    return counts


def main():
    for d in (LOGS, SQLD, STATE):
        os.makedirs(d, exist_ok=True)

    identity = {
        "captured_at": now(),
        "sw_vers": subprocess.run(["sw_vers"], capture_output=True, text=True).stdout.strip(),
        "uname_m": subprocess.run(["uname", "-m"], capture_output=True, text=True).stdout.strip(),
        "uname_sr": subprocess.run(["uname", "-s", "-r"], capture_output=True, text=True).stdout.strip(),
        "sqlite3": subprocess.run(["sqlite3", "--version"], capture_output=True, text=True).stdout.strip(),
        "git_head": subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip(),
        "git_status": subprocess.run(["git", "-C", REPO, "status", "--porcelain=v1"], capture_output=True, text=True).stdout.strip(),
        "binary": BIN,
        "binary_sha256": hashlib.sha256(open(BIN, "rb").read()).hexdigest(),
        "binary_bytes": os.path.getsize(BIN),
        "tauri_conf_sha256": hashlib.sha256(
            open(os.path.join(REPO, "src-tauri/desktop/tauri.conf.json"), "rb").read()
        ).hexdigest(),
        "tauri_conf_untracked_diff": subprocess.run(
            ["git", "-C", REPO, "diff", "--stat", "--", "src-tauri/desktop/tauri.conf.json"],
            capture_output=True,
            text=True,
        ).stdout.strip(),
    }
    strings = subprocess.run(["strings", "-a", BIN], capture_output=True, text=True).stdout
    identity["embedded_commit_hits"] = strings.count("16928d44fa1ecdaa31294efe1fc49bae2feac74c")
    m = re.findall(r"([0-9a-z]{6,10})-16928d4", strings)
    identity["embedded_build_id"] = m[0] if m else None
    save_json("identity.json", identity)
    log(f"identity {json.dumps(identity, sort_keys=True)}")
    record("V0", "binary-is-the-head", "embedded commit == 16928d44", identity["embedded_commit_hits"] > 0 and identity["embedded_build_id"] is not None, identity["embedded_commit_hits"] > 0)
    record("V0", "tauri.conf.json-unmodified", "", identity["tauri_conf_untracked_diff"], identity["tauri_conf_untracked_diff"] == "")

    db1 = os.path.join(RUN, "db1")
    db1_path = dbpath(db1)
    CYCLES = int(os.environ.get("E2E_CYCLES", "30"))

    # ---------------------------------------------------------------- DB1
    first_cycle = None
    for cycle in range(CYCLES):
        d = Daemon(f"db1-c{cycle:02d}", db1, f"sess-g-e2e-db1-{cycle:02d}")
        d.start()
        if cycle == 0:
            mig = d.call(
                "db.migrate",
                {"idempotency_key": "e2e-g-006-migrate-db1", "failure_injection": "none"},
                "cid-006-g-e2e-migrate-01",
            )
            log(f"db1 migrate -> {json.dumps(mig.get('result') or mig.get('error'))}")
            record("V1", "db1-migrated", "state=MIGRATED", (mig.get("result") or {}).get("state"), (mig.get("result") or {}).get("state") == "MIGRATED")
        r1 = d.tick(f"cid-006-g-e2e-c{cycle:02d}-aa")
        r2 = d.tick(f"cid-006-g-e2e-c{cycle:02d}-bb")
        r3 = d.tick(f"cid-006-g-e2e-c{cycle:02d}-cc")
        if cycle == 0:
            first_cycle = {"r1": r1, "r2": r2, "instance_id": d.pub["instance_id"]}
            # DB counts around the duplicate observation.
            before = health_db_counts(db1_path)
            d.tick(f"cid-006-g-e2e-c{cycle:02d}-cc")
            after = health_db_counts(db1_path)
            first_cycle["dup_before"] = before
            first_cycle["dup_after"] = after
            dup_eid = r3["last_append"]["event_id"]
            rec = sq_rows(
                db1_path,
                f"SELECT event_id,cursor,event_type FROM events WHERE event_id='{dup_eid}';",
                "V1-duplicate-event-row",
            )
            rec_out = sq_rows(
                db1_path,
                f"SELECT outbox_id,state,attempts,lease_owner FROM outbox WHERE outbox_id='obx-{dup_eid}';",
                "V1-duplicate-outbox-row",
            )
            first_cycle["dup_event_rows"] = rec
            first_cycle["dup_outbox_rows"] = rec_out
            record(
                "V1",
                "duplicate-observation-no-second-row",
                "second observation outcome=duplicate, one events row, one outbox row",
                {"outcome": r3["last_append"]["outcome"], "event_rows": len(rec), "outbox_rows": len(rec_out), "counts_equal": before == after},
                r3["last_append"]["outcome"] == "duplicate" and len(rec) == 1 and len(rec_out) == 1 and before == after,
            )
            record(
                "V1",
                "duplicate-same-cursor",
                "duplicate reports the existing cursor/event_id",
                f"{r1['last_append']['event_id']}@{r1['last_append']['cursor']} == {r2['last_append']['event_id']}@{r2['last_append']['cursor']}",
                r1["last_append"]["event_id"] == r2["last_append"]["event_id"] and r1["last_append"]["cursor"] == r2["last_append"]["cursor"],
            )
        else:
            same = (
                r3["last_append"]["event_id"] == r2["last_append"]["event_id"]
                and r3["last_append"]["cursor"] == r2["last_append"]["cursor"]
            )
            record(
                "V1",
                f"cycle{cycle:02d}-tick-outcomes",
                "first=inserted, third=duplicate at the second observation's cursor",
                f"{r1['last_append']['outcome']}/{r2['last_append']['outcome']}/{r3['last_append']['outcome']} same_as_prev={same}",
                r1["last_append"]["outcome"] == "inserted" and r3["last_append"]["outcome"] == "duplicate" and same,
            )
        save_json(f"V2-cycle{cycle:02d}-lease.json", {
            "instance_id": d.pub["instance_id"],
            "rows": sq_rows(db1_path, f"SELECT outbox_id,state,attempts,lease_owner,lease_expires_at,created_at FROM outbox WHERE lease_owner='{d.pub['instance_id']}' ORDER BY created_at;", f"V2-cycle{cycle:02d}-lease"),
            "lease_delta_seconds": sq_rows(db1_path, f"SELECT round((julianday(lease_expires_at)-julianday(created_at))*86400,1) FROM outbox WHERE lease_owner='{d.pub['instance_id']}' ORDER BY created_at;", f"V2-cycle{cycle:02d}-lease-delta"),
        })

        if cycle == CYCLES - 1:
            # ---- bounded replay, on a live instance with a populated store
            page_all = []
            after = 0
            pages = []
            while True:
                resp = d.call("event.replay", {"after_cursor": after, "limit": 1000}, f"cid-006-g-e2e-page-{len(pages):02d}")
                if "error" in resp:
                    raise RuntimeError(f"event.replay failed: {resp['error']}")
                result = resp["result"]
                pages.append({"after": after, "len": len(result["events"]), "next_cursor": result["next_cursor"],
                              "cursors": [e["cursor"] for e in result["events"]]})
                page_all.extend(result["events"])
                if not result["events"]:
                    break
                after = result["next_cursor"]
                if len(pages) > 20:
                    break
            save_json("V4-pages.json", pages)
            with open(os.path.join(STATE, "V6-real-page-1.json"), "w") as fh:
                fh.write(json.dumps({"after_cursor": 0, "limit": 1000}, sort_keys=True) + "\n")
            # keep the exact daemon bytes of the first page for the V6 layer probe
            first = d.call("event.replay", {"after_cursor": 0, "limit": 1000}, "cid-006-g-e2e-page-capture")
            with open(os.path.join(STATE, "V6-real-daemon-page.json"), "w") as fh:
                json.dump(first["result"], fh)
            db_cursors = [int(x) for x in sq(db1_path, "SELECT group_concat(cursor, ',') FROM (SELECT cursor FROM events ORDER BY cursor ASC);").split(",") if x]
            paged = [e["cursor"] for e in page_all]
            strictly = all(b > a for a, b in zip(paged, paged[1:]))
            record("V1", "pages-strictly-increasing", "every page row cursor > previous and > after_cursor", f"n={len(paged)} strictly={strictly}", strictly)
            bad_cursor = sq_one(db1_path, "SELECT count(*) FROM (SELECT cursor, LAG(cursor) OVER (ORDER BY cursor) AS prev FROM events) WHERE prev IS NOT NULL AND cursor <= prev;", "V1-sql-monotonic")
            dup_ids = sq_one(db1_path, "SELECT count(*) FROM (SELECT event_id FROM events GROUP BY event_id HAVING count(*) > 1);", "V1-sql-duplicate-event-ids")
            dup_keys = sq_one(db1_path, "SELECT count(*) FROM (SELECT idempotency_key FROM outbox GROUP BY idempotency_key HAVING count(*) > 1);", "V1-sql-duplicate-outbox-keys")
            record("V1", "sql-monotonic-and-unique", "0 non-increasing cursor pairs, 0 duplicate event_id, 0 duplicate outbox idempotency_key", f"pairs={bad_cursor} dup_ids={dup_ids} dup_keys={dup_keys}", bad_cursor == "0" and dup_ids == "0" and dup_keys == "0")
            record("V1", "pages-equal-db-rows", "concatenated pages == sqlite3 ordered cursors (no gap, no repeat)", f"paged={len(paged)} db={len(db_cursors)} equal={paged == db_cursors}", paged == db_cursors)
            record("V1", f"page-len-{pages[0]['len']}-of-{len(paged)}", "first page len == min(limit,50) (needs >50 stored rows)", f"{pages[0]['len']} of {len(paged)}", pages[0]["len"] == 50 and len(paged) > 50)
            record("V4", "limit1000-50-rows", "limit=1000 -> 50 rows", f"{pages[0]['len']}", pages[0]["len"] == 50)
            record(
                "V4",
                "limit1000-truthful-next-cursor",
                "next_cursor == last cursor of the page",
                f"{pages[0]['next_cursor']} == {pages[0]['cursors'][-1]}",
                pages[0]["next_cursor"] == pages[0]["cursors"][-1],
            )
            empty = d.call("event.replay", {"after_cursor": 999999, "limit": 50}, "cid-006-g-e2e-page-empty")["result"]
            record("V4", "empty-page", "0 rows and next_cursor==999999", f"rows={len(empty['events'])} next={empty['next_cursor']}", len(empty["events"]) == 0 and empty["next_cursor"] == 999999)

            cases = [
                ("limit-0", {"after_cursor": 0, "limit": 0}),
                ("after-negative", {"after_cursor": -1, "limit": 10}),
                ("limit-1001", {"after_cursor": 0, "limit": 1001}),
                ("missing-limit", {"after_cursor": 0}),
                ("missing-after", {"limit": 10}),
                ("extra-field", {"after_cursor": 0, "limit": 10, "page": 2}),
                ("limit-string", {"after_cursor": 0, "limit": "10"}),
            ]
            rejects = []
            for name, params in cases:
                runs = []
                for attempt in (1, 2):
                    resp = d.call("event.replay", params, f"cid-006-g-e2e-rj-{name}-{attempt}")
                    runs.append({"code": resp.get("error", {}).get("code"), "message": resp.get("error", {}).get("message"), "has_result": "result" in resp})
                rejects.append({"case": name, "params": params, "runs": runs,
                                "stable": runs[0] == runs[1] and runs[0]["code"] == "IPC_INVALID_ARGUMENT" and not runs[0]["has_result"]})
            save_json("V4-rejections.json", rejects)
            for entry in rejects:
                record("V4", f"reject-{entry['case']}", "IPC_INVALID_ARGUMENT, stable across two calls", f"{entry['runs'][0]['code']}: {entry['runs'][0]['message']} stable={entry['stable']}", entry["stable"])

            # ---- outbox <-> event transaction invariant and lease shape
            orphan_outbox = sq_one(db1_path, "SELECT count(*) FROM outbox o LEFT JOIN events e ON e.event_id=substr(o.outbox_id,5) WHERE e.event_id IS NULL;", "V2-outbox-without-event")
            orphan_event = sq_one(db1_path, "SELECT count(*) FROM events e LEFT JOIN outbox o ON o.outbox_id='obx-'||e.event_id WHERE e.event_type='daemon.health.changed' AND o.outbox_id IS NULL;", "V2-event-without-outbox")
            counts = health_db_counts(db1_path)
            record("V2", "outbox-enqueued-with-event", "0 outbox rows without event, 0 health events without outbox, counts equal", f"orphan_outbox={orphan_outbox} orphan_event={orphan_event} health={counts['health_events']} outbox={counts['outbox_rows']}", orphan_outbox == "0" and orphan_event == "0" and counts["health_events"] == counts["outbox_rows"])
            last = d.pub["instance_id"]
            lease = sq_rows(db1_path, f"SELECT state,attempts,lease_owner,lease_expires_at IS NOT NULL,round((julianday(lease_expires_at)-julianday(created_at))*86400) FROM outbox WHERE lease_owner='{last}';", "V2-final-lease-shape")
            record("V2", "enqueue-lease-owner-is-instance", "state=processing, attempts=0, lease_owner=instance, expiry ~600s", json.dumps(lease[:2]), bool(lease) and all(r[0] == "processing" and r[1] == "0" and r[2] == last and r[3] == "1" and 590 <= float(r[4]) <= 610 for r in lease))

            # no drain on graceful shutdown, verified from the DB right after exit
            pre = health_db_counts(db1_path)
            pre_rows = sq_rows(db1_path, f"SELECT outbox_id,state,attempts FROM outbox WHERE lease_owner='{last}' ORDER BY outbox_id;", "V5-db1-pre-shutdown")
        sd = d.stop_graceful(f"e2e-g-006-shutdown-{cycle:02d}")
        state = (sd.get("result") or {}).get("state")
        code = d.wait_exit()
        if cycle == CYCLES - 1:
            post = health_db_counts(db1_path)
            post_rows = sq_rows(db1_path, f"SELECT outbox_id,state,attempts FROM outbox WHERE lease_owner='{last}' ORDER BY outbox_id;", "V5-db1-post-shutdown")
            stopped_rows = sq_rows(db1_path, f"SELECT event_id,event_type,json_extract(payload_json,'$.state') FROM events WHERE aggregate_id='{last}' ORDER BY cursor;", "V5-db1-instance-events")
            record("V5", "shutdown-appends-stopped-only", "STOPPED event appended, zero terminal outbox rows added by shutdown", f"pre={pre} post={post} stopped_events={[r for r in stopped_rows if r[2]=='STOPPED']}", (post["dispatch_unknown"] == pre["dispatch_unknown"] and post["delivered"] == pre["delivered"] and any(r[2] == "STOPPED" for r in stopped_rows)))
            unchanged = all(row in post_rows for row in pre_rows)
            record("V5", "shutdown-no-drain", "every pre-shutdown processing row still present, processing, attempts unchanged; nothing terminal was added", f"pre_rows={len(pre_rows)} post_rows={len(post_rows)} all_pre_unchanged={unchanged}", unchanged and len(post_rows) == len(pre_rows) + 1)
            record("V5", "shutdown-exit-code", "rc=0", code, code == 0)
            pid = d.proc.pid
            record("V5", "shutdown-no-orphan", "pid gone (kill -0 fails), no process holds the runtime dir", {"pid": pid, "alive": pid_alive(pid), "pgrep": pgrep(d.rt)}, (not pid_alive(pid)) and not pgrep(d.rt))
            record("V5", "shutdown-lock-released", "flock acquirable after exit", lock_probe(d.rt), lock_probe(d.rt) == "ACQUIRED")
            pub_after = d.read_pub()
            record("V5", "stopped-publication", "daemon.json stopped=true", pub_after.get("stopped"), pub_after.get("stopped") is True)
            # second shutdown of the same dead daemon is refused by the OS transport
            try:
                d.call("system.shutdown", {"mode": "graceful", "idempotency_key": "e2e-g-006-shutdown-repeat"}, "cid-006-g-e2e-sd-repeat", timeout=1.0)
                record("V5", "second-shutdown-transport", "connection refused after exit", "answered", False)
            except OSError as exc:
                record("V5", "second-shutdown-transport", "connection refused after exit", f"{type(exc).__name__}: {exc}", True)
        else:
            record("V5", f"cycle{cycle:02d}-shutdown", "state=STOPPED rc=0", f"{state}/{code}", state == "STOPPED" and code == 0)

    # ---------------------------------------------------------------- DB2 (V2)
    db2 = os.path.join(RUN, "db2")
    db2_path = dbpath(db2)
    a2 = Daemon("db2-a", db2, "sess-g-e2e-db2-a")
    a2.start()
    a2.call("db.migrate", {"idempotency_key": "e2e-g-006-migrate-db2", "failure_injection": "none"}, "cid-006-g-e2e-migrate-02")
    a2.tick("cid-006-g-e2e-db2-tick-1")
    inst_a2 = a2.pub["instance_id"]
    record("V2", "db2-lock-held-while-alive", "flock refused while the owner is alive", lock_probe(a2.rt), lock_probe(a2.rt).startswith("HELD"))
    pre_shutdown_rows = sq_rows(db2_path, "SELECT outbox_id,state,attempts,lease_owner FROM outbox ORDER BY outbox_id;", "V5-db2-pre-shutdown")
    a2.stop_graceful("e2e-g-006-db2-a-stop")
    a2.wait_exit()
    post_shutdown_rows = sq_rows(db2_path, "SELECT outbox_id,state,attempts,lease_owner FROM outbox ORDER BY outbox_id;", "V5-db2-post-shutdown")
    record("V5", "db2-no-drain", "rows unchanged, STOPPED row added, still processing", {"pre": len(pre_shutdown_rows), "post": len(post_shutdown_rows), "states": sorted({r[1] for r in post_shutdown_rows})}, len(post_shutdown_rows) == len(pre_shutdown_rows) + 1 and all(r[1] == "processing" for r in post_shutdown_rows) and all(r in post_shutdown_rows for r in pre_shutdown_rows))

    b2 = Daemon("db2-b", db2, "sess-g-e2e-db2-b")
    b2.start()
    inst_b2 = b2.pub["instance_id"]
    time.sleep(0.2)
    pending = sq_rows(db2_path, "SELECT outbox_id,state,attempts,lease_owner IS NULL FROM outbox ORDER BY outbox_id;", "V2-db2-after-reclaim")
    record("V2", "startup-reclaim", "dead-owner rows handed back to pending, attempts untouched", json.dumps(pending), all(r[1] == "pending" and r[3] == "1" for r in pending) and len(pending) == 2)
    save_json("V2-db2-after-reclaim.json", {"rows": pending, "instance": inst_b2})

    # quiet period: claimable rows exist, no request tick -> no advance
    q0 = health_db_counts(db2_path)
    h0 = b2.read_pub()["heartbeat_seq"]
    time.sleep(6.5)
    q1 = health_db_counts(db2_path)
    h1 = b2.read_pub()["heartbeat_seq"]
    save_json("V2-quiet-period.json", {"before": q0, "after": q1, "heartbeat_before": h0, "heartbeat_after": h1, "seconds": 6.5})
    record("V2", "quiet-period-no-advance", "6.5s with no request: outbox terminal count and events unchanged", {"before": q0, "after": q1}, q0 == q1)
    record("V2", "quiet-period-heartbeat-advances", "heartbeat_seq advances during the quiet period", f"{h0} -> {h1}", h1 >= h0 + 5)

    steps = []
    for tick in range(1, 5):
        b2.tick(f"cid-006-g-e2e-db2-tick-{tick}")
        c = health_db_counts(db2_path)
        steps.append({"tick": tick, "terminal": c["dispatch_unknown"], "pending": c["pending"], "processing": c["processing"], "unknown_events": c["unknown_events"]})
        save_json(f"V2-db2-step-{tick}.json", c)
    save_json("V2-db2-steps.json", steps)
    record("V2", "one-step-per-tick", "terminal 1,2 then saturated at 2; unknown events 1,2,2,2", json.dumps(steps), [s["terminal"] for s in steps] == [1, 2, 2, 2] and [s["unknown_events"] for s in steps] == [1, 2, 2, 2])
    attempts = sq_rows(db2_path, "SELECT outbox_id,state,attempts FROM outbox WHERE state='dispatch_unknown' ORDER BY outbox_id;", "V2-db2-terminal-attempts")
    record("V2", "terminal-attempts-1", "each reclaimed row terminated once with attempts=1", json.dumps(attempts), len(attempts) == 2 and all(r[2] == "1" for r in attempts))
    b2.stop_graceful("e2e-g-006-db2-b-stop")
    b2.wait_exit()

    # ---------------------------------------------------------------- DB3 (V3 SIGKILL)
    db3 = os.path.join(RUN, "db3")
    db3_path = dbpath(db3)
    d3 = Daemon("db3-d", db3, "sess-g-e2e-db3-d")
    d3.start()
    d3.call("db.migrate", {"idempotency_key": "e2e-g-006-migrate-db3", "failure_injection": "none"}, "cid-006-g-e2e-migrate-03")
    d3.tick("cid-006-g-e2e-db3-tick-1")
    inst_d3 = d3.pub["instance_id"]
    pre_kill = sq_rows(db3_path, "SELECT outbox_id,state,attempts,lease_owner,lease_expires_at FROM outbox;", "V3-pre-kill")
    d3.kill9()
    rc = d3.wait_exit()
    log(f"db3 SIGKILL rc={rc}")
    pub_after_kill = d3.read_pub()
    killed_rows = sq_rows(db3_path, "SELECT outbox_id,state,attempts,lease_owner FROM outbox;", "V3-after-kill")
    record("V3", "sigkill-is-real", "exit by signal 9, publication not stopped", {"rc": rc, "stopped": pub_after_kill.get("stopped")}, rc == -signal.SIGKILL and pub_after_kill.get("stopped") is False)
    record("V3", "sigkill-leaves-processing-row", "row still processing, leased by the dead instance, attempts=0", json.dumps(killed_rows), killed_rows == [r[:4] for r in pre_kill] and all(r[1] == "processing" and r[3] == inst_d3 for r in killed_rows))
    record("V3", "sigkill-lock-released", "flock acquirable after SIGKILL", lock_probe(d3.rt), lock_probe(d3.rt) == "ACQUIRED")

    e3 = Daemon("db3-e", db3, "sess-g-e2e-db3-e")
    e3.start()
    time.sleep(0.2)
    reclaimed = sq_rows(db3_path, "SELECT outbox_id,state,attempts,lease_owner FROM outbox;", "V3-after-reclaim")
    record("V3", "successor-reclaims-once", "state pending, attempts untouched (0), once", json.dumps(reclaimed), all(r[1] == "pending" and r[2] == "0" for r in reclaimed) and len(reclaimed) == 1)
    with open(os.path.join(LOGS, "daemon-db3-e.log")) as fh:
        recovery_log = [line for line in fh if "outbox.recovery" in line]
    record("V3", "reclaim-log-once", "exactly one outbox.recovery line with reclaimed=1", recovery_log, len(recovery_log) == 1 and "reclaimed=1" in recovery_log[0])

    target = reclaimed[0][0]
    e3.tick("cid-006-g-e2e-db3-e-tick-1")
    term = sq_rows(db3_path, f"SELECT state,attempts,lease_owner IS NULL,last_error FROM outbox WHERE outbox_id='{target}';", "V3-terminal")
    unknown = sq_rows(db3_path, f"SELECT event_id,event_type,payload_json FROM events WHERE event_type='outbox.dispatch.unknown';", "V3-unknown-events")
    record("V3", "terminal-dispatch-unknown", "state=dispatch_unknown, attempts=1, lease cleared, last_error=action_not_registered", json.dumps(term), term == [["dispatch_unknown", "1", "1", "action_not_registered"]])
    record("V3", "one-unknown-event", "exactly one outbox.dispatch.unknown event for the reclaimed outbox_id", json.dumps(unknown), len(unknown) == 1 and target in unknown[0][2])
    snapshot = {"state": term, "unknown": len(unknown), "counts": health_db_counts(db3_path)}
    save_json("V3-after-first-tick.json", snapshot)
    later = []
    for tick in (2, 3, 4):
        e3.tick(f"cid-006-g-e2e-db3-e-tick-{tick}")
        term2 = sq_rows(db3_path, f"SELECT state,attempts,lease_owner IS NULL,last_error FROM outbox WHERE outbox_id='{target}';", f"V3-terminal-tick{tick}")
        unknown2 = sq_rows(db3_path, "SELECT count(*) FROM events WHERE event_type='outbox.dispatch.unknown';", f"V3-unknown-count-tick{tick}")
        later.append({"tick": tick, "row": term2, "unknown_count": unknown2[0][0]})
    save_json("V3-later-ticks.json", later)
    record("V3", "later-ticks-unchanged", "state/attempts unchanged, still exactly one unknown event", json.dumps(later), all(x["row"] == [["dispatch_unknown", "1", "1", "action_not_registered"]] and x["unknown_count"] == "1" for x in later))
    with open(os.path.join(LOGS, "daemon-db3-e.log")) as fh:
        dispatch_lines = [line for line in fh if "outcome=dispatch_unknown" in line]
    record("V3", "single-terminal-log", "exactly one dispatch_unknown log line, attempts=1", dispatch_lines, len(dispatch_lines) == 1 and "attempts=1" in dispatch_lines[0])
    e3.stop_graceful("e2e-g-006-db3-e-stop")
    e3.wait_exit()
    record("V5", "db3-cleanup-no-orphan", "no daemon left", pgrep(e3.rt), not pgrep(e3.rt))

    # ---------------------------------------------------------------- V6 capture
    log("V6 real daemon page captured at state/V6-real-daemon-page.json")

    verdicts = {}
    for r in RESULTS:
        verdicts.setdefault(r["check"], []).append(r["verdict"])
    summary = {k: {"pass": v.count("PASS"), "fail": v.count("FAIL")} for k, v in verdicts.items()}
    save_json("results.json", {"results": RESULTS, "summary": summary, "identity": identity})
    log(f"summary {json.dumps(summary)}")
    fails = [r for r in RESULTS if r["verdict"] == "FAIL"]
    print(json.dumps({"summary": summary, "fails": fails}, indent=2))
    return 0 if not fails else 1


if __name__ == "__main__":
    sys.exit(main())
