#!/usr/bin/env python3
"""G-E2E driver for TASK-I1.1-006 (head 1feeadbefcd1af78eba30815867dd653ef63acc9).

Drives the REAL `maestro-desktop --daemon` OS process over its real loopback
JSON-RPC socket and inspects the REAL SQLite file from OUTSIDE the app with the
system `sqlite3` CLI. No mocks, no in-process substitution.

Every observation is appended to a JSON result file so the markdown report can
quote exact values. Nothing here writes to the repository except the evidence
directory this script is launched from (the runtime/db data live in /tmp).
"""

import fcntl
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import time

EXE = "/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-006/src-tauri/desktop/target/debug/maestro-desktop"
SQLITE = "/usr/bin/sqlite3"
PROBE = "/tmp/maestro-shutdown-probe/target/debug/shutdown-probe"

RESULTS = []
RAW = []


def record(step, verdict, **detail):
    entry = {"step": step, "verdict": verdict}
    entry.update(detail)
    RESULTS.append(entry)
    print(f"[{verdict}] {step} {json.dumps(detail, ensure_ascii=False)}", flush=True)


def raw(tag, text):
    RAW.append({"tag": tag, "text": text})
    print(f"--- {tag} ---\n{text}", flush=True)


def sh(cmd, timeout=60):
    proc = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=timeout)
    return proc.returncode, proc.stdout.strip(), proc.stderr.strip()


def sql_rows(db, query):
    # json.dumps gives a double-quoted shell-safe-ish string; use single quotes
    # with embedded double quotes preserved verbatim.
    proc = subprocess.run([SQLITE, "-json", db, query], capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"sqlite3 failed: {proc.stderr.strip()}")
    out = proc.stdout.strip()
    return json.loads(out) if out else []


class Daemon:
    def __init__(self, root, tag):
        self.root = root
        self.tag = tag
        self.runtime_dir = os.path.join(root, "runtime")
        self.db_dir = root
        self.log_path = os.path.join(root, f"daemon-{tag}.log")
        self.proc = None
        self.instance_id = None
        self.port = None
        self.token = None
        self.pid = None

    def start(self):
        os.makedirs(self.runtime_dir, exist_ok=True)
        log = open(self.log_path, "ab")
        self.proc = subprocess.Popen(
            [
                EXE,
                "--daemon",
                "--runtime-dir",
                self.runtime_dir,
                "--parent-pid",
                str(os.getpid()),
                "--session-id",
                f"sess-{self.tag}-{int(time.time())}",
                "--db-dir",
                self.db_dir,
            ],
            stdin=subprocess.PIPE,  # held open: EOF would be a parent death
            stdout=log,
            stderr=subprocess.STDOUT,
            cwd="/tmp",
        )
        deadline = time.time() + 15
        while time.time() < deadline:
            try:
                with open(os.path.join(self.runtime_dir, "daemon.json")) as handle:
                    runtime = json.load(handle)
                if runtime.get("port") and runtime.get("pid") == self.proc.pid and not runtime.get("stopped"):
                    self.instance_id = runtime["instance_id"]
                    self.port = runtime["port"]
                    self.token = runtime["token"]
                    self.pid = runtime["pid"]
                    return runtime
            except Exception:
                pass
            if self.proc.poll() is not None:
                raise RuntimeError(f"daemon {self.tag} exited early rc={self.proc.returncode}")
            time.sleep(0.02)
        raise RuntimeError(f"daemon {self.tag} never published")

    def runtime_file(self):
        with open(os.path.join(self.runtime_dir, "daemon.json")) as handle:
            return json.load(handle)

    def rpc(self, method, params, cid):
        frame = {
            "auth": self.token,
            "request": {
                "jsonrpc": "2.0",
                "id": cid,
                "method": method,
                "params": params,
            },
        }
        payload = json.dumps(frame) + "\n"
        with socket.create_connection(("127.0.0.1", self.port), timeout=10) as sock:
            sock.settimeout(10)
            sock.sendall(payload.encode())
            buf = b""
            while not buf.endswith(b"\n"):
                chunk = sock.recv(65536)
                if not chunk:
                    break
                buf += chunk
        shell = json.loads(buf.decode())
        return shell["response"]

    def status(self, cid):
        response = self.rpc("system.getStatus", {}, cid)
        if "error" in response:
            raise RuntimeError(f"getStatus error: {response['error']}")
        return response["result"]

    def shutdown_raw(self, cid, key):
        return self.rpc("system.shutdown", {"mode": "graceful", "idempotency_key": key}, cid)

    def wait_exit(self, timeout=10):
        return self.proc.wait(timeout=timeout)

    def kill9(self):
        os.kill(self.proc.pid, signal.SIGKILL)
        return self.proc.wait(timeout=10)


def events(db):
    return sql_rows(
        db,
        "SELECT cursor,event_id,event_type,aggregate_id,correlation_id,payload_json "
        "FROM events ORDER BY cursor ASC",
    )


def outbox(db):
    return sql_rows(
        db,
        "SELECT outbox_id,event_type,state,attempts,lease_owner,lease_expires_at,"
        "idempotency_key,last_error,created_at FROM outbox ORDER BY created_at ASC, outbox_id ASC",
    )


def summary(db):
    return {
        "events": len(events(db)),
        "max_cursor": (events(db)[-1]["cursor"] if events(db) else 0),
        "unknown_events": len([e for e in events(db) if e["event_type"] == "outbox.dispatch.unknown"]),
        "health_events": len([e for e in events(db) if e["event_type"] == "daemon.health.changed"]),
        "outbox_rows": len(outbox(db)),
        "outbox_states": sorted({(r["outbox_id"], r["state"], r["attempts"]) for r in outbox(db)}),
    }


def main():
    run_id = time.strftime("%Y%m%dT%H%M%SZ", time.gmtime())
    root = f"/tmp/maestro-e2e-006/{run_id}"
    if os.path.exists(root):
        shutil.rmtree(root)
    os.makedirs(root, exist_ok=True)
    db = os.path.join(root, "maestro.db")
    record("run.start", "INFO", run_id=run_id, root=root, db=db, exe=EXE)

    # ------------------------------------------------------------------ B
    d1 = Daemon(root, "d1")
    runtime = d1.start()
    record(
        "B.1 daemon started (real OS process)",
        "PASS" if d1.proc.poll() is None else "FAIL",
        pid=d1.proc.pid,
        instance_id=d1.instance_id,
        port=d1.port,
        runtime_file=runtime,
    )
    record("B.1b db file exists before migrate", "INFO", exists=os.path.exists(db))

    migrate = d1.rpc("db.migrate", {"idempotency_key": "e2e006-migrate-0001", "failure_injection": "none"}, "cid-e2e006-migrate-0001")
    record("B.2 db.migrate over real IPC", "PASS" if "result" in migrate else "FAIL", response=migrate)
    record("B.2b db file after migrate", "INFO", exists=os.path.exists(db), size=os.path.getsize(db) if os.path.exists(db) else None)

    st1 = d1.status("cid-e2e006-status-0001")
    record(
        "B.3 first observation (inserted)",
        "PASS" if st1["last_append"]["outcome"] == "inserted" else "FAIL",
        outcome=st1["last_append"]["outcome"],
        event_id=st1["last_append"]["event_id"],
        cursor=st1["last_append"]["cursor"],
        event_cursor=st1["event_cursor"],
        outbox=st1["outbox"],
        instance_id=st1["instance_id"],
        heartbeat_seq=st1["heartbeat_seq"],
    )
    rows_e = events(db)
    rows_o = outbox(db)
    raw("B.3 events table (sqlite3, outside the app)", json.dumps(rows_e, indent=1))
    raw("B.3 outbox table (sqlite3, outside the app)", json.dumps(rows_o, indent=1))
    o1 = rows_o[0]
    record(
        "B.4 enqueued row carries the current instance lease",
        "PASS"
        if o1["lease_owner"] == d1.instance_id and o1["lease_expires_at"] and o1["state"] == "processing" and o1["attempts"] == 0
        else "FAIL",
        outbox_id=o1["outbox_id"],
        lease_owner=o1["lease_owner"],
        current_instance_id=d1.instance_id,
        lease_expires_at=o1["lease_expires_at"],
        state=o1["state"],
        attempts=o1["attempts"],
        idempotency_key=o1["idempotency_key"],
    )
    record(
        "B.4b event and outbox row are one pair (same committed fact)",
        "PASS"
        if len(rows_e) == 1 and len(rows_o) == 1 and rows_o[0]["event_type"] == rows_e[0]["event_type"] == "daemon.health.changed"
        else "FAIL",
        events=len(rows_e),
        outbox_rows=len(rows_o),
    )

    st2 = d1.status("cid-e2e006-status-0002")
    summary_b = summary(db)
    record(
        "B.5 repeated identical observation -> duplicate, no second row",
        "PASS"
        if st2["last_append"]["outcome"] == "duplicate"
        and st2["last_append"]["cursor"] == st1["last_append"]["cursor"]
        and st2["last_append"]["event_id"] == st1["last_append"]["event_id"]
        and st2["event_cursor"] == st1["event_cursor"]
        and summary_b["events"] == 1
        and summary_b["outbox_rows"] == 1
        else "FAIL",
        outcome=st2["last_append"]["outcome"],
        event_id=st2["last_append"]["event_id"],
        cursor=st2["last_append"]["cursor"],
        db=summary_b,
    )

    before_idle = summary(db)
    hb_before = d1.runtime_file()["heartbeat_seq"]
    time.sleep(4.0)
    after_idle = summary(db)
    hb_after = d1.runtime_file()["heartbeat_seq"]
    record(
        "B.6 four seconds with zero requests: DB does not move, process stays alive",
        "PASS"
        if before_idle == after_idle and hb_after > hb_before and d1.proc.poll() is None
        else "FAIL",
        before=before_idle,
        after=after_idle,
        heartbeat_seq_before=hb_before,
        heartbeat_seq_after=hb_after,
    )

    # ------------------------------------------------------------------ C
    pid1 = d1.proc.pid
    rc1 = d1.kill9()
    time.sleep(0.4)
    ps_code, ps_out, _ = sh(f"ps -p {pid1}")
    killed_snapshot = summary(db)
    record(
        "C.1 SIGKILL leaves an orphaned processing row owned by the dead instance",
        "PASS"
        if ps_code != 0
        and any(r["outbox_id"] == o1["outbox_id"] and r["state"] == "processing" and r["attempts"] == 0 and r["lease_owner"] == d1.instance_id for r in outbox(db))
        else "FAIL",
        pid=pid1,
        process_gone=ps_code != 0,
        signal_rc=rc1,
        ps_output=ps_out,
        db=killed_snapshot,
    )
    lock_path = os.path.join(d1.runtime_dir, "daemon.lock")
    lock_free_after_kill = False
    try:
        with open(lock_path, "r+") as handle:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            lock_free_after_kill = True
            fcntl.flock(handle.fileno(), fcntl.LOCK_UN)
    except OSError as error:
        lock_free_after_kill = f"BLOCKED:{error}"
    record(
        "C.2 kernel released the instance lock on abnormal exit",
        "PASS" if lock_free_after_kill is True else "FAIL",
        lock_path=lock_path,
        lock_acquirable=lock_free_after_kill,
    )

    d2 = Daemon(root, "d2")
    runtime2 = d2.start()
    record("C.3 successor daemon started", "INFO", pid=d2.proc.pid, instance_id=d2.instance_id, port=d2.port)
    recovery_line = ""
    with open(d2.log_path) as handle:
        for line in handle:
            if "outbox.recovery" in line:
                recovery_line = line.strip()
    record(
        "C.4 startup recovery pass log (exactly one reclaimed row)",
        "PASS" if "reclaimed=1" in recovery_line else "FAIL",
        log_line=recovery_line,
    )
    time.sleep(3.0)
    after_reclaim = summary(db)
    o1_after_reclaim = [r for r in outbox(db) if r["outbox_id"] == o1["outbox_id"]][0]
    record(
        "C.5 with no request the reclaimed row is only pending (no timer dispatch)",
        "PASS"
        if o1_after_reclaim["state"] == "pending"
        and o1_after_reclaim["attempts"] == 0
        and o1_after_reclaim["lease_owner"] is None
        and after_reclaim["unknown_events"] == 0
        else "FAIL",
        outbox_row=o1_after_reclaim,
        db=after_reclaim,
    )

    st3 = d2.status("cid-e2e006-recover-0001")
    rows_o3 = outbox(db)
    o1_t1 = [r for r in rows_o3 if r["outbox_id"] == o1["outbox_id"]][0]
    unknown3 = [e for e in events(db) if e["event_type"] == "outbox.dispatch.unknown"]
    raw("C.6 events after the first request tick", json.dumps(events(db), indent=1))
    raw("C.6 outbox after the first request tick", json.dumps(rows_o3, indent=1))
    record(
        "C.6 one request tick settles exactly one row to dispatch_unknown, attempts=1",
        "PASS"
        if o1_t1["state"] == "dispatch_unknown"
        and o1_t1["attempts"] == 1
        and o1_t1["lease_owner"] is None
        and len(unknown3) == 1
        and json.loads(unknown3[0]["payload_json"]).get("outbox_id") == o1["outbox_id"]
        else "FAIL",
        outbox_row=o1_t1,
        unknown_event=unknown3[0] if unknown3 else None,
        status_last_append=st3["last_append"],
    )

    st4 = d2.status("cid-e2e006-recover-0002")
    snap_t2 = summary(db)
    o1_t2 = [r for r in outbox(db) if r["outbox_id"] == o1["outbox_id"]][0]
    st5 = d2.status("cid-e2e006-recover-0003")
    snap_t3 = summary(db)
    o1_t3 = [r for r in outbox(db) if r["outbox_id"] == o1["outbox_id"]][0]
    record(
        "C.7 later ticks neither re-send nor re-terminate the terminal row",
        "PASS"
        if o1_t2 == o1_t3
        and o1_t3["state"] == "dispatch_unknown"
        and o1_t3["attempts"] == 1
        and snap_t2["unknown_events"] == snap_t3["unknown_events"] == 1
        else "FAIL",
        after_tick2=o1_t2,
        after_tick3=o1_t3,
        unknown_events_tick2=snap_t2["unknown_events"],
        unknown_events_tick3=snap_t3["unknown_events"],
    )

    # ------------------------------------------------------------------ D
    # External consistency poller: while the daemon commits new facts, read
    # both tables inside one read snapshot from another process. A health event
    # committed without its outbox row (i.e. not the same transaction) would
    # show up here as a one-sided count.
    import sqlite3 as pysqlite
    import threading

    poller_state = {"reads": 0, "mismatches": [], "errors": 0, "stop": False}

    def poll_pairs():
        while not poller_state["stop"]:
            try:
                conn = pysqlite.connect(f"file:{db}?mode=ro", uri=True, timeout=2.0)
                try:
                    conn.execute("PRAGMA query_only=1")
                    row = conn.execute(
                        "SELECT (SELECT COUNT(*) FROM events WHERE event_type='daemon.health.changed'), "
                        "(SELECT COUNT(*) FROM outbox WHERE event_type='daemon.health.changed')"
                    ).fetchone()
                finally:
                    conn.close()
                poller_state["reads"] += 1
                if row[0] != row[1]:
                    poller_state["mismatches"].append(row)
            except Exception:
                poller_state["errors"] += 1
            time.sleep(0.005)

    poller = threading.Thread(target=poll_pairs, daemon=True)
    poller.start()

    # Close d2 through the daemon's own shutdown arm so the instance lock is
    # released before the next generation starts (a graceful stop leaves two
    # processing rows behind by design; the successor reclaims them).
    d2.shutdown_raw("cid-e2e006-d2-stop-0001", "e2e006-d2-stop")
    try:
        d2.wait_exit()
    except subprocess.TimeoutExpired:
        d2.kill9()

    cycles = 0
    while len(events(db)) < 62 and cycles < 30:
        cycles += 1
        d = Daemon(root, f"c{cycles:02d}")
        d.start()
        d.status(f"cid-e2e006-cycle{cycles:02d}-st01")
        d.shutdown_raw(f"cid-e2e006-cycle{cycles:02d}-sd01", f"e2e006-cycle-{cycles:02d}")
        try:
            d.wait_exit()
        except subprocess.TimeoutExpired:
            d.kill9()
    live = Daemon(root, "live")
    live.start()
    live.status("cid-e2e006-live-st01")
    total = len(events(db))
    record("D.1 organic event population via real restarts", "INFO", cycles=cycles, total_events=total)

    first_page = live.rpc("event.replay", {"after_cursor": 0, "limit": 1000}, "cid-e2e006-replay-0001")
    page = first_page["result"]
    cursors = [event["cursor"] for event in page["events"]]
    record(
        "D.2 limit=1000 is clamped to 50 rows",
        "PASS" if len(page["events"]) == 50 and len(cursors) == 50 else "FAIL",
        requested_limit=1000,
        returned=len(page["events"]),
        total_events=total,
        first_cursor=cursors[0],
        last_cursor=cursors[-1],
        next_cursor=page["next_cursor"],
    )
    record(
        "D.2b next_cursor is the last returned cursor and cursors strictly increase",
        "PASS" if page["next_cursor"] == cursors[-1] and all(b > a for a, b in zip(cursors, cursors[1:])) else "FAIL",
        next_cursor=page["next_cursor"],
        last_cursor=cursors[-1],
        strictly_increasing=all(b > a for a, b in zip(cursors, cursors[1:])),
    )

    seen = list(cursors)
    cursor = page["next_cursor"]
    pages = 1
    while True:
        nxt = live.rpc("event.replay", {"after_cursor": cursor, "limit": 50}, f"cid-e2e006-page-{pages:04d}")["result"]
        pages += 1
        if not nxt["events"]:
            record(
                "D.3 empty page echoes after_cursor as next_cursor",
                "PASS" if nxt["next_cursor"] == cursor else "FAIL",
                after_cursor=cursor,
                next_cursor=nxt["next_cursor"],
            )
            break
        assert nxt["events"][0]["cursor"] > cursor, "page must start strictly after after_cursor"
        seen.extend(event["cursor"] for event in nxt["events"])
        cursor = nxt["next_cursor"]
        if pages > 20:
            break
    record(
        "D.3b paging covers the store without gaps or repeats",
        "PASS" if seen == sorted(set(seen)) and len(seen) == total and seen[-1] == summary(db)["max_cursor"] else "FAIL",
        pages=pages,
        collected=len(seen),
        total_events=total,
        max_cursor=summary(db)["max_cursor"],
        first=seen[0],
        last=seen[-1],
    )

    negatives = {
        "limit=0": {"after_cursor": 0, "limit": 0},
        "limit=-1": {"after_cursor": 0, "limit": -1},
        "limit=1001": {"after_cursor": 0, "limit": 1001},
        "after_cursor=-1": {"after_cursor": -1, "limit": 10},
        "extra field": {"after_cursor": 0, "limit": 10, "foo": 1},
        "missing limit": {"after_cursor": 0},
        "missing after_cursor": {"limit": 10},
    }
    for index, (label, params) in enumerate(negatives.items()):
        response = live.rpc("event.replay", params, f"cid-e2e006-neg-{index:04d}")
        error = response.get("error", {})
        record(
            f"D.4 reject {label} with a stable code",
            "PASS" if error.get("code") == "IPC_INVALID_ARGUMENT" and error.get("retryable") is False else "FAIL",
            params=params,
            code=error.get("code"),
            message=error.get("message"),
            retryable=error.get("retryable"),
        )

    poller_state["stop"] = True
    poller.join(timeout=5)
    pairs = sql_rows(
        db,
        "SELECT (SELECT COUNT(*) FROM events WHERE event_type='daemon.health.changed') AS health_events, "
        "(SELECT COUNT(*) FROM outbox WHERE event_type='daemon.health.changed') AS health_outbox",
    )[0]
    record(
        "D.5 externally observed: every health event has its outbox row in the same commit",
        "PASS" if not poller_state["mismatches"] and pairs["health_events"] == pairs["health_outbox"] else "FAIL",
        external_reads=poller_state["reads"],
        mismatches=poller_state["mismatches"],
        read_errors=poller_state["errors"],
        final_pair=pairs,
    )

    # ------------------------------------------------------------------ D.6
    schema_sql = sql_rows(db, "SELECT sql FROM sqlite_master WHERE type='table' AND name='events'")[0]["sql"]
    indexes = sql_rows(db, "SELECT name, [unique] FROM pragma_index_list('events')")
    copy_db = os.path.join(root, "unique-check.db")
    sh(f'{SQLITE} {db} ".backup {copy_db}"')
    inserted = sql_rows(db, "SELECT event_id FROM events LIMIT 1")[0]["event_id"]
    dup_code, dup_out, dup_err = sh(
        f"{SQLITE} {copy_db} \"INSERT INTO events (event_id,event_type,aggregate_type,aggregate_id,source,"
        f"payload_json,occurred_at,recorded_at) SELECT event_id,event_type,aggregate_type,aggregate_id,source,"
        f"payload_json,occurred_at,recorded_at FROM events WHERE event_id='{inserted}';\""
    )
    record(
        "D.6 events.event_id UNIQUE really rejects a second row with the same id",
        "PASS" if dup_code != 0 and "UNIQUE constraint failed: events.event_id" in dup_err else "FAIL",
        event_id=inserted,
        copy_db=copy_db,
        sqlite_exit=dup_code,
        sqlite_error=dup_err,
        index_list=indexes,
        has_unique_in_ddl="event_id TEXT NOT NULL UNIQUE" in schema_sql,
    )

    # ------------------------------------------------------------------ E
    log_accounting = {}
    for name in ("daemon-d1.log", "daemon-d2.log"):
        path = os.path.join(root, name)
        with open(path) as handle:
            lines = handle.read().splitlines()
        log_accounting[name] = {
            "health_inserted": len([l for l in lines if "event=daemon.health.changed outcome=inserted" in l]),
            "health_duplicate": len([l for l in lines if "event=daemon.health.changed outcome=duplicate" in l]),
            "recovery_lines": len([l for l in lines if "command=outbox.recovery" in l]),
            "dispatch_unknown": len([l for l in lines if "outcome=dispatch_unknown" in l]),
        }
    record(
        "E.0 per-instance log accounting (one append line per transition attempt)",
        "PASS"
        if log_accounting["daemon-d1.log"]["health_inserted"] == 1
        and log_accounting["daemon-d1.log"]["health_duplicate"] == 1
        and log_accounting["daemon-d2.log"]["recovery_lines"] == 1
        else "FAIL",
        accounting=log_accounting,
    )

    before_stop = live.runtime_file()
    pid_live = live.proc.pid
    probe = subprocess.run([PROBE, live.runtime_dir, "live"], capture_output=True, text=True, timeout=60)
    raw("E.1 supervisor shutdown probe (production seam, two calls)", probe.stdout.strip() + probe.stderr.strip())
    first_state = second_state = None
    for line in probe.stdout.splitlines():
        if line.startswith("FIRST"):
            first_state = line
        if line.startswith("SECOND"):
            second_state = line
    record(
        "E.1 graceful shutdown via the shipped supervisor seam",
        "PASS" if first_state and "state=STOPPED" in first_state else "FAIL",
        first=first_state,
        exit_code=probe.returncode,
        publication_before=before_stop,
    )
    record(
        "E.2 second shutdown returns ALREADY_STOPPED",
        "PASS" if second_state and "state=ALREADY_STOPPED" in second_state else "FAIL",
        second=second_state,
    )
    try:
        rc = live.wait_exit(timeout=10)
    except subprocess.TimeoutExpired:
        rc = "TIMEOUT"
        live.kill9()
    time.sleep(0.5)
    ps_code, _, _ = sh(f"ps -p {pid_live}")
    after_stop = live.runtime_file()
    record(
        "E.3 daemon process really exited and publication says stopped",
        "PASS" if rc == 0 and ps_code != 0 and after_stop.get("stopped") is True else "FAIL",
        pid=pid_live,
        exit_code=rc,
        process_gone=ps_code != 0,
        publication_after=after_stop,
    )

    connect_refused = None
    try:
        with socket.create_connection(("127.0.0.1", live.port), timeout=2):
            connect_refused = False
    except OSError as error:
        connect_refused = type(error).__name__
    record(
        "E.4 published port no longer accepts connections",
        "PASS" if connect_refused not in (False, None) else "FAIL",
        port=live.port,
        connect_error=connect_refused,
    )

    lock_ok = False
    try:
        with open(lock_path, "r+") as handle:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            lock_ok = True
            fcntl.flock(handle.fileno(), fcntl.LOCK_UN)
    except OSError as error:
        lock_ok = f"BLOCKED:{error}"
    record("E.5 no instance-lock leak after graceful shutdown", "PASS" if lock_ok is True else "FAIL", lock_acquirable=lock_ok)

    third = subprocess.run([PROBE, live.runtime_dir, "after"], capture_output=True, text=True, timeout=60)
    raw("E.6 supervisor shutdown after the process is gone", third.stdout.strip())
    record(
        "E.6 shutdown after exit is still ALREADY_STOPPED (never a second exit)",
        "PASS" if "state=ALREADY_STOPPED" in third.stdout else "FAIL",
        stdout=third.stdout.strip(),
    )

    pg_code, pg_out, _ = sh('ps -Ao pid,ppid,command | grep -F "maestro-desktop --daemon" | grep -v grep')
    record(
        "E.7 no orphan daemon process left on the host",
        "PASS" if pg_code != 0 and not pg_out else "FAIL",
        ps_output=pg_out,
    )
    leftover = sorted(os.listdir(live.runtime_dir))
    record("E.8 runtime directory contents", "INFO", files=leftover)

    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "results.json")
    payload = {
        "run_id": run_id,
        "root": root,
        "db": db,
        "exe": EXE,
        "results": RESULTS,
        "raw": RAW,
        "logs": {},
    }
    for name in sorted(os.listdir(root)):
        if name.endswith(".log"):
            with open(os.path.join(root, name)) as handle:
                payload["logs"][name] = handle.read()
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=1)

    failures = [entry for entry in RESULTS if entry["verdict"] == "FAIL"]
    print(f"\nSUMMARY: {len(RESULTS)} checks, {len(failures)} FAIL")
    for entry in failures:
        print("  FAILED:", entry["step"])
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
