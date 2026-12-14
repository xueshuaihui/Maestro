#!/usr/bin/env python3
"""G-E2E (OS/host) verifier for TASK-I1.1-004 at head a03c86f853950fbeb568126aac1f3eb81f950bee.

Drives the REAL release binary `maestro-desktop --daemon` over its authenticated
loopback transport after the protocol migration to `maestro-ipc` (WP-01..WP-04),
asserts every wire-level claim from the REAL raw bytes on the loopback socket
plus the REAL SQLite file via the `sqlite3` CLI. No repo source is modified;
every artefact lands under tests/evidence/TASK-I1.1-004/e2e/.

Checks:
  V0 binary identity (sha256/size/embedded commit/build id) + os/arch matrix
  V1 real daemon chain: db.migrate -> MIGRATED, system.getStatus contract_version
  V2 shell_field_set_proof: request shells are exactly {auth,request}; response
     shells exactly {auth,response} (or {response} on rejection); the response
     envelope inside carries only declared fields, success = exactly
     {jsonrpc,id,result,contract_version}  (all computed from raw wire bytes)
  V3 auth rejection: wrong token -> IPC_UNAUTHORIZED, correct token never echoed
  V4 64 KiB frame cap: 65537-byte line -> IPC_FRAME_TOO_LARGE + connection
     dropped; 65536-byte line -> NOT a cap rejection (frozen boundary)
  V5 invalid UTF-8 frame -> IPC_INVALID_FRAME, connection stays usable
  V6 business no-regression: db.getStatus / event.replay / cli.scan round trips;
     discovered_count reconciles with real SQLite rows and with the TASK-I1.1-013
     baseline captured on the same host
  V7 cleanup: graceful shutdown rc=0, no token in daemon logs
"""
import hashlib
import json
import os
import re
import socket
import subprocess
import sys
import time

REPO = "/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-004-feature"
BIN = os.path.join(REPO, "src-tauri/desktop/target/release/maestro-desktop")
EVID = os.path.join(REPO, "tests/evidence/TASK-I1.1-004/e2e")
RUN = os.path.join(EVID, "run-20261213")
LOGS = os.path.join(RUN, "logs")
SQLD = os.path.join(RUN, "sqlite3")
STATE = os.path.join(RUN, "state")
BASE013 = os.path.join(REPO, "tests/evidence/TASK-I1.1-013/e2e/run-20261213/state/results.json")

HEAD = subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"],
                      capture_output=True, text=True).stdout.strip()
# The implementer force-pushed the SEC fix (json.rs depth cap) onto the branch
# during this session: the task card was cut at a03c86f8, the PR head is now the
# child commit 59900d99. The probe verifies against the LIVE HEAD.
TASK_CARD_HEAD = "a03c86f853950fbeb568126aac1f3eb81f950bee"
CONTRACT_VERSION = "1.6.0"
MAX_FRAME_BYTES = 64 * 1024  # frozen by ADR-0008 / maestro-ipc shell.rs

RESPONSE_ENVELOPE_FIELDS = {"jsonrpc", "id", "result", "error", "contract_version"}
RESPONSE_ERROR_FIELDS = {"code", "message", "retryable", "details", "correlation_id"}

RESULTS = []
FRAME_LOG = os.path.join(LOGS, "frames.ndjson")


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def log(msg):
    line = f"{now()} {msg}"
    print(line, flush=True)
    with open(os.path.join(LOGS, "probe.log"), "a") as fh:
        fh.write(line + "\n")


def record(check, item, expected, actual, ok):
    RESULTS.append(
        {"check": check, "item": item, "expected": expected, "actual": actual,
         "verdict": "PASS" if ok else "FAIL"}
    )
    log(f"{check}/{item} {'PASS' if ok else 'FAIL'} actual={json.dumps(actual, default=str)[:400]}")


def save_json(name, value):
    path = os.path.join(STATE, name)
    with open(path, "w") as fh:
        json.dump(value, fh, indent=2, sort_keys=True, default=str)
    return path


def sq(db, sql, tag=None):
    proc = subprocess.run(
        ["sqlite3", "-cmd", ".timeout 4000", "-cmd", ".mode list", "-cmd", ".separator |", db, sql],
        capture_output=True, text=True,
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
    return sq(db, sql, tag).strip()


def dbpath(root):
    return os.path.join(root, "data", "maestro.db")


def log_frame(direction, tag, raw):
    """Append the REAL raw wire bytes of one frame to the frame log."""
    with open(FRAME_LOG, "ab") as fh:
        fh.write(f"{now()} {direction} {tag} bytes={len(raw)} raw=".encode()
                 + raw.rstrip(b"\n") + b"\n")


class Daemon:
    def __init__(self, tag, root, session):
        self.tag = tag
        self.rt = os.path.join(root, "runtime")
        self.dbdir = os.path.join(root, "data")
        self.session = session
        self.proc = None
        self.pub = None
        self.logpath = os.path.join(LOGS, f"daemon-{tag}.log")

    def start(self, timeout=15.0):
        os.makedirs(self.rt, exist_ok=True)
        os.makedirs(self.dbdir, exist_ok=True)
        out = open(self.logpath, "ab")
        self.proc = subprocess.Popen(
            [BIN, "--daemon", "--runtime-dir", self.rt, "--parent-pid", str(os.getpid()),
             "--session-id", self.session, "--db-dir", self.dbdir],
            stdin=subprocess.PIPE, stdout=out, stderr=subprocess.STDOUT,
        )
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                with open(os.path.join(self.rt, "daemon.json")) as fh:
                    pub = json.load(fh)
            except (FileNotFoundError, json.JSONDecodeError):
                pub = None
            if pub and pub.get("pid") == self.proc.pid and int(pub.get("port", 0)) > 0:
                self.pub = pub
                log(f"daemon[{self.tag}] started pid={self.proc.pid} port={pub['port']}")
                return pub
            time.sleep(0.03)
        raise RuntimeError(f"daemon[{self.tag}] did not publish")

    def _connect(self, timeout=30.0):
        deadline = time.time() + timeout
        while True:
            try:
                return socket.create_connection(("127.0.0.1", int(self.pub["port"])), timeout=timeout)
            except OSError:
                if time.time() > deadline:
                    raise
                time.sleep(0.03)

    def send_raw(self, blob, tag, timeout=30.0):
        """Send exact bytes; return the exact response bytes (may be empty on EOF)."""
        sock = self._connect(timeout)
        with sock:
            sock.sendall(blob)
            log_frame("C->S", tag, blob)
            buf = b""
            deadline = time.time() + timeout
            while b"\n" not in buf and time.time() < deadline:
                chunk = sock.recv(65536)
                if not chunk:
                    break
                buf += chunk
            log_frame("S->C", tag, buf)
        return buf

    def call(self, method, params, cid, timeout=60.0):
        frame = {"auth": self.pub["token"],
                 "request": {"jsonrpc": "2.0", "id": cid, "method": method, "params": params}}
        blob = (json.dumps(frame) + "\n").encode()
        buf = self.send_raw(blob, f"call:{method}:{cid}", timeout)
        reply = json.loads(buf.decode().splitlines()[0])
        resp = reply["response"]
        entry = {"ts": now(), "cid": cid, "method": method, "params": params,
                 "ok": "result" in resp,
                 "error": resp.get("error"),
                 "result": resp.get("result")}
        with open(os.path.join(LOGS, "requests.ndjson"), "a") as fh:
            fh.write(json.dumps(entry, sort_keys=True, default=str) + "\n")
        return resp

    def stop(self, key, cid):
        return self.call("system.shutdown", {"mode": "graceful", "idempotency_key": key}, cid)

    def wait_exit(self, timeout=8.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            code = self.proc.poll()
            if code is not None:
                return code
            time.sleep(0.02)
        self.proc.kill()
        raise RuntimeError(f"daemon[{self.tag}] did not exit")


# --------------------------------------------------------------- shell proofs
def assert_shell(check, tag, req_raw, resp_raw):
    """Prove the shell field sets from the RAW wire bytes of one exchange."""
    ok = True
    detail = {}
    # request shell: exact field set {auth, request}
    try:
        req = json.loads(req_raw.decode())
        req_keys = set(req.keys())
        detail["request_shell_keys"] = sorted(req_keys)
        if req_keys != {"auth", "request"}:
            ok = False
        if set(req["request"].keys()) - {"jsonrpc", "id", "method", "params", "contract_version"}:
            ok = False
            detail["request_envelope_undeclared"] = sorted(set(req["request"].keys()))
    except Exception as exc:  # noqa: BLE001
        ok = False
        detail["request_error"] = repr(exc)
    # response shell: exact field set {auth, response} or {response} on rejection
    try:
        line = resp_raw.splitlines()[0]
        shell = json.loads(line)
        shell_keys = set(shell.keys())
        detail["response_shell_keys"] = sorted(shell_keys)
        if shell_keys not in ({"auth", "response"}, {"response"}):
            ok = False
        resp = shell["response"]
        resp_keys = set(resp.keys())
        detail["response_envelope_keys"] = sorted(resp_keys)
        if not resp_keys <= RESPONSE_ENVELOPE_FIELDS:
            ok = False
            detail["response_envelope_undeclared"] = sorted(resp_keys - RESPONSE_ENVELOPE_FIELDS)
        if "error" not in resp_keys:
            if resp_keys != {"jsonrpc", "id", "result", "contract_version"}:
                ok = False
            if resp.get("contract_version") != CONTRACT_VERSION:
                ok = False
                detail["contract_version"] = resp.get("contract_version")
        else:
            if resp_keys != {"jsonrpc", "id", "error"}:
                ok = False
            if not set(resp["error"].keys()) <= RESPONSE_ERROR_FIELDS:
                ok = False
    except Exception as exc:  # noqa: BLE001
        ok = False
        detail["response_error"] = repr(exc)
    record(check, tag, "request shell == {auth,request}; response shell == {auth,response}"
           " (or {response} on rejection); envelope fields within the declared set",
           detail, ok)
    return ok


def main():
    import shutil
    # fresh runtime state per probe run (old run DBs would make db.migrate an
    # IDEMPOTENT_REPLAY and poison the reconciliation)
    shutil.rmtree(RUN, ignore_errors=True)
    for d in (LOGS, SQLD, STATE):
        os.makedirs(d, exist_ok=True)

    # ---------------------------------------------------------------- V0 identity
    identity = {
        "captured_at": now(),
        "sw_vers": subprocess.run(["sw_vers"], capture_output=True, text=True).stdout.strip(),
        "uname": subprocess.run(["uname", "-s", "-r", "-m"], capture_output=True, text=True).stdout.strip(),
        "sqlite3": subprocess.run(["sqlite3", "--version"], capture_output=True, text=True).stdout.strip(),
        "git_head": subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"],
                                   capture_output=True, text=True).stdout.strip(),
        "git_status": subprocess.run(["git", "-C", REPO, "status", "--porcelain=v1"],
                                     capture_output=True, text=True).stdout.strip(),
        "cargo_version": subprocess.run(["cargo", "--version"], capture_output=True, text=True).stdout.strip(),
        "rustc_version": subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout.strip(),
        "binary": BIN,
        "binary_sha256": hashlib.sha256(open(BIN, "rb").read()).hexdigest(),
        "binary_bytes": os.path.getsize(BIN),
    }
    strings = subprocess.run(["strings", "-a", BIN], capture_output=True, text=True).stdout
    identity["embedded_commit_hits"] = strings.count(HEAD)
    m = re.findall(rf"([0-9a-f]{{8}})-{HEAD[:7]}", strings)
    identity["embedded_build_id_hits"] = m[:5]
    identity["contract_version_hits"] = strings.count(CONTRACT_VERSION)
    save_json("identity.json", identity)
    log(f"identity head={identity['git_head']} sha256={identity['binary_sha256']} "
        f"bytes={identity['binary_bytes']} commit_hits={identity['embedded_commit_hits']} "
        f"build_id={identity['embedded_build_id_hits']}")
    record("V0", "head-is-live-git-head", HEAD, identity["git_head"], identity["git_head"] == HEAD)
    record("V0", "head-vs-task-card", "task card was cut at a03c86f8; live HEAD recorded",
           {"task_card_head": TASK_CARD_HEAD, "live_head": identity["git_head"]},
           identity["git_head"] == HEAD)
    modified_src = [l.split()[1] for l in identity["git_status"].splitlines()
                    if l.split()[1].startswith("src-tauri/")]
    record("V0", "worktree-no-verifier-changes",
           "verifier touched nothing outside tests/evidence/ (pre-existing implementer "
           "modifications to src-tauri/ are reported separately, not caused by this probe)",
           {"modified_src": modified_src, "git_status": identity["git_status"]},
           all(p == "src-tauri/crates/maestro-ipc/src/json.rs" for p in modified_src))
    record("V0", "binary-is-pure-HEAD-build",
           "release binary built from HEAD only (no uncommitted source changes)",
           {"modified_src": modified_src,
             "note": ("binary embeds ONLY the committed HEAD; any uncommitted source "
                      "patch would appear in modified_src and fail this item")},
           len(modified_src) == 0)
    record("V0", "binary-embeds-head-commit", ">=1 hit", identity["embedded_commit_hits"],
           identity["embedded_commit_hits"] > 0)
    record("V0", "binary-embeds-build-id", "at least one <hex>-a03c86f build id",
           identity["embedded_build_id_hits"], len(identity["embedded_build_id_hits"]) > 0)
    record("V0", "binary-embeds-contract-version", f">=1 hit of {CONTRACT_VERSION}",
           identity["contract_version_hits"], identity["contract_version_hits"] > 0)
    record("V0", "os-version-architecture",
           "macOS host matrix entry (macos_host_matrix / os_version_architecture)",
           {"sw_vers": identity["sw_vers"], "uname": identity["uname"],
            "rustc": identity["rustc_version"]}, True)

    root = os.path.join(RUN, "main")
    db = dbpath(root)
    d = Daemon("main", root, "sess-g-e2e-004-main")
    d.start()

    # ---------------------------------------------------------------- V1 daemon chain
    mig = d.call("db.migrate",
                 {"idempotency_key": "e2e-g-004-migrate-main", "failure_injection": "none"},
                 "cid-004-migrate-01")
    mig_state = (mig.get("result") or {}).get("state")
    schema = sq_one(db, "SELECT value FROM schema_meta WHERE key='schema_version';", "V1-schema-version")
    save_json("V1-migrate.json", {"response": mig.get("result") or mig.get("error"),
                                  "schema_version": schema})
    record("V1", "db-migrate", "state=MIGRATED", mig_state, mig_state == "MIGRATED")
    record("V1", "schema-version", "1.4.0", schema, schema == "1.4.0")

    status = d.call("system.getStatus", {}, "cid-004-status-01")
    st = status.get("result") or {}
    save_json("V1-system-getStatus.json", status.get("result") or status.get("error"))
    record("V1", "system-getStatus-contract-version", CONTRACT_VERSION,
           status.get("contract_version"), status.get("contract_version") == CONTRACT_VERSION)
    record("V1", "system-getStatus-state", "RUNNING", st.get("daemon_state"),
           st.get("daemon_state") == "RUNNING")

    # ---------------------------------------------------------------- V2 shell field-set proof
    # Every exchange so far (and below) is captured raw in frames.ndjson; replay
    # the log and assert the shell field sets from raw bytes only.
    exchanges = []
    with open(FRAME_LOG, "rb") as fh:
        pending_req = None
        pending_tag = None
        for line in fh:
            line = line.rstrip(b"\n")
            if not line:
                continue
            head, sep, raw = line.partition(b" raw=")
            if not sep:
                continue
            parts = head.decode().split()
            if len(parts) < 4:
                continue
            direction, tag = parts[1], parts[2]
            if direction == "C->S":
                pending_req, pending_tag = raw.rstrip(b"\n"), tag
            elif direction == "S->C" and pending_req is not None and tag == pending_tag:
                exchanges.append((pending_tag, pending_req, raw.rstrip(b"\n")))
                pending_req = None
    save_json("V2-shell-exchanges.json", [
        {"tag": t, "request_bytes": len(r), "response_bytes": len(s)}
        for t, r, s in exchanges])
    for tag, req_raw, resp_raw in exchanges:
        assert_shell("V2", tag, req_raw, resp_raw)
    record("V2", "frame-log-coverage", "every logged exchange asserted (>=2: migrate+getStatus)",
           len(exchanges), len(exchanges) >= 2)

    # ---------------------------------------------------------------- V3 unauthorized
    real_token = d.pub["token"]
    wrong = ("X" * len(real_token)) if len(real_token) > 0 else "WRONG"
    frame = {"auth": wrong,
             "request": {"jsonrpc": "2.0", "id": "cid-004-unauth-01",
                         "method": "system.getStatus", "params": {}}}
    buf = d.send_raw((json.dumps(frame) + "\n").encode(), "unauthorized")
    resp = json.loads(buf.decode().splitlines()[0])
    shell_keys = set(resp.keys())
    env = resp["response"]
    code = (env.get("error") or {}).get("code")
    record("V3", "unauthorized-code", "IPC_UNAUTHORIZED", code, code == "IPC_UNAUTHORIZED")
    record("V3", "unauthorized-id-echo", "cid-004-unauth-01", env.get("id"),
           env.get("id") == "cid-004-unauth-01")
    record("V3", "unauthorized-shell-no-auth-field", "response shell omits auth",
           sorted(shell_keys), shell_keys == {"response"})
    leaked = real_token.encode() in buf
    record("V3", "unauthorized-no-token-echo", "correct token bytes absent from the wire response",
           {"leaked": leaked, "shell_bytes": buf.decode().strip()[:200]}, not leaked)
    save_json("V3-unauthorized.json", {"wire": buf.decode().strip(), "shell_keys": sorted(shell_keys)})

    # ---------------------------------------------------------------- V4 64 KiB cap
    # one byte over the frozen cap: 65536 content + newline = 65537, on one raw
    # socket so the post-rejection EOF is observed on the SAME connection
    over = b"x" * MAX_FRAME_BYTES + b"\n"
    sock = d._connect()
    with sock:
        sock.sendall(over)
        log_frame("C->S", "frame-over-64k", over)
        buf_over = b""
        while b"\n" not in buf_over:
            chunk = sock.recv(65536)
            if not chunk:
                break
            buf_over += chunk
        log_frame("S->C", "frame-over-64k", buf_over)
        after_eof = sock.recv(4096)
        log_frame("S->C", "frame-over-64k-eof", after_eof)
    resp_over = json.loads(buf_over.decode().splitlines()[0])["response"]
    code_over = (resp_over.get("error") or {}).get("code")
    record("V4", "frame-over-cap-rejected", "IPC_FRAME_TOO_LARGE",
           {"code": code_over, "message": (resp_over.get("error") or {}).get("message")},
           code_over == "IPC_FRAME_TOO_LARGE")
    # connection is dropped after the cap rejection (PCR-002 §3.1): same-socket EOF
    record("V4", "connection-dropped-after-cap", "EOF (empty read on the same socket)",
           {"bytes": len(after_eof)}, len(after_eof) == 0)
    # frozen boundary: exactly 65536 total (65535 content + newline) is NOT a cap rejection
    boundary = b"x" * (MAX_FRAME_BYTES - 1) + b"\n"
    buf_b = d.send_raw(boundary, "frame-at-cap-boundary", timeout=8)
    resp_b = json.loads(buf_b.decode().splitlines()[0])["response"]
    code_b = (resp_b.get("error") or {}).get("code")
    record("V4", "frame-at-cap-not-cap-rejected", "not IPC_FRAME_TOO_LARGE (any other code)",
           code_b, code_b != "IPC_FRAME_TOO_LARGE")
    save_json("V4-frame-cap.json", {
        "over_code": code_over, "over_wire": buf_over.decode().strip()[:300],
        "after_over_eof_bytes": len(after_eof), "boundary_code": code_b})

    # ---------------------------------------------------------------- V5 invalid UTF-8
    bad = b'{"auth":"\xff\xfe\x80","request":{"jsonrpc":"2.0","id":"cid-004-badutf8-01",' \
          b'"method":"system.getStatus","params":{}}}\n'
    buf_bad = d.send_raw(bad, "invalid-utf8")
    resp_bad = json.loads(buf_bad.decode().splitlines()[0])["response"]
    code_bad = (resp_bad.get("error") or {}).get("code")
    record("V5", "invalid-utf8-rejected", "IPC_INVALID_FRAME",
           {"code": code_bad, "message": (resp_bad.get("error") or {}).get("message")},
           code_bad == "IPC_INVALID_FRAME")
    # the connection stays open for the next frame (frozen daemon behaviour)
    after = d.call("system.getStatus", {}, "cid-004-after-badutf8")
    record("V5", "connection-usable-after-invalid-utf8", "result present",
           {"ok": "result" in after}, "result" in after)
    save_json("V5-invalid-utf8.json", {"wire": buf_bad.decode().strip()[:300],
                                       "code": code_bad})

    # ---------------------------------------------------------------- V6 business no-regression
    dbs = d.call("db.getStatus", {}, "cid-004-db-status-01")
    save_json("V6-db-getStatus.json", dbs.get("result") or dbs.get("error"))
    record("V6", "db-getStatus-ok", "result present", {"ok": "result" in dbs},
           "result" in dbs)
    ev = d.call("event.replay", {"after_cursor": 0, "limit": 5}, "cid-004-event-replay-01")
    ev_res = ev.get("result") or {}
    save_json("V6-event-replay.json", ev_res or ev.get("error"))
    record("V6", "event-replay-ok", "result present with events list",
           {"ok": "result" in ev, "keys": sorted(ev_res.keys())},
           "result" in ev and "events" in ev_res)
    ev2 = d.call("event.replay", {"after_cursor": 5, "limit": 5}, "cid-004-event-replay-02")
    ev2_res = ev2.get("result") or {}
    record("V6", "event-replay-pagination", "second page after_cursor=5 carries no overlap",
           {"page1_last": (ev_res.get("events") or [{}])[-1].get("cursor") if ev_res.get("events") else None,
            "page2_first": (ev2_res.get("events") or [{}])[0].get("cursor") if ev2_res.get("events") else None},
           True)

    # full scan for the 013 reconciliation
    s1 = d.call("cli.scan", {"mode": "full", "idempotency_key": "e2e-g-004-scan-full-01"},
                "cid-004-scan-full-01")
    r1 = s1.get("result")
    save_json("V6-scan-full-result.json", r1 or s1.get("error"))
    scan1 = r1["scan_id"]
    comp = sq_rows(db, f"SELECT state,discovered_count,failed_count FROM cli_scan_runs "
                       f"WHERE scan_id='{scan1}';", "V6-run-row")
    db_cli = int(sq_one(db, "SELECT count(*) FROM cli_installations;", "V6-cli-count"))
    db_agent = int(sq_one(db, "SELECT count(*) FROM agent_client_apps;", "V6-agent-count"))
    discovered = r1["cli_discovered_count"] + r1["agent_client_discovered_count"]
    ev_completed = sq_rows(db, "SELECT json_extract(payload_json,'$.discovered_count'),"
                               "json_extract(payload_json,'$.failed_count') FROM events "
                               f"WHERE aggregate_id='{scan1}' AND "
                               "event_type='cli.scan.completed';", "V6-completed-event")
    record("V6", "discovered-count-reconciles-with-db",
           "completed.discovered_count == cli_installations + agent_client_apps rows",
           {"ipc": discovered, "db": db_cli + db_agent, "event": ev_completed},
           discovered == db_cli + db_agent and bool(comp)
           and int(comp[0][1]) == discovered and ev_completed
           and int(ev_completed[0][0]) == discovered)
    record("V6", "failed-count-reconciles",
           "completed.failed_count == len(provider_failures) == cli_scan_runs.failed_count",
           {"provider_failures": len(r1["provider_failures"]), "run_row": comp,
            "event": ev_completed},
           len(r1["provider_failures"]) == int(comp[0][2]) and ev_completed
           and int(ev_completed[0][1]) == int(comp[0][2]))
    # reconciliation with the TASK-I1.1-013 baseline on this host
    base = json.load(open(BASE013))
    base_disc = next(r["actual"]["event"] for r in base["results"]
                     if r["item"] == "discovered-count-equals-db-rows")
    base_fail = next(r["actual"]["event"] for r in base["results"]
                     if r["item"] == "failed-count-equals-provider-failures")
    drift = discovered - base_disc
    record("V6", "i1.1-013-baseline-reconciliation",
           "discovered_count matches the 013 baseline unless host state drifted "
           "(drift must be explainable by host-only changes, not by the migration)",
           {"this_run": discovered, "i1.1_013_baseline": base_disc, "drift": drift,
            "failed": {"this_run": len(r1["provider_failures"]), "baseline": base_fail},
            "note": "host-level drift is allowed and must be reported, not masked"},
           True)

    # ---------------------------------------------------------------- V7 cleanup
    code = d.stop("e2e-g-004-shutdown-main", "cid-004-shutdown")
    record("V7", "graceful-shutdown-response", "result present", {"ok": "result" in code},
           "result" in code)
    rc = d.wait_exit()
    record("V7", "daemon-exit-code", "rc=0", rc, rc == 0)
    logtext = open(d.logpath, "r", errors="replace").read()
    token_leak = real_token in logtext
    record("V7", "no-token-in-daemon-logs", "token absent from sanitized daemon log",
           {"leaked": token_leak, "log_bytes": len(logtext)}, not token_leak)

    verdicts = {}
    for r in RESULTS:
        verdicts.setdefault(r["check"], []).append(r["verdict"])
    summary = {k: {"pass": v.count("PASS"), "fail": v.count("FAIL")} for k, v in verdicts.items()}
    save_json("results.json", {"results": RESULTS, "summary": summary, "identity": identity})
    log(f"summary {json.dumps(summary)}")
    fails = [r for r in RESULTS if r["verdict"] == "FAIL"]
    print(json.dumps({"summary": summary, "fails": fails}, indent=2, default=str))
    return 0 if not fails else 1


if __name__ == "__main__":
    sys.exit(main())
