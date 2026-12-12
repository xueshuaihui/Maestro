#!/usr/bin/env python3
"""Independent G-CLIENT driver for TASK-I1.1-013 verifier round (AC-01..AC-05).

Every scenario step is driven through the real Maestro Desktop Client GUI:
AXUIElement reads, AXPress on real controls, AX focus + the application's own
Edit > Select All / Paste menu commands for numeric input (no synthetic
keystrokes, no CGEventPost, no IPC client, no CLI, no mock).

Numbers typed into "After cursor" reach React only through a real editing
command: AXValue writes are ignored by the controlled antd Input, while a
clipboard paste performed by the app's own menu replaces the selection and
fires the input event React listens to.
"""
import datetime
import hashlib
import json
import pathlib
import re
import subprocess
import time

HERE = pathlib.Path(__file__).resolve().parent
EVID = HERE.parent
AX = "/tmp/axgui013"
PID = int((EVID / "logs/client-pid.txt").read_text().strip())
RUNTIME = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop"

LINE_RE = re.compile(
    r"^(\s*)(AX\w+) T=\[(.*?)\] D=\[(.*?)\] V=\[(.*?)\] H=\[(.*?)\] ID=\[(.*?)\] A=\[(.*?)\]\s*$")


def now():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def logline(text):
    with (EVID / "logs/actions.log").open("a") as f:
        f.write("%s %s\n" % (now(), text))


# ---------------------------------------------------------------- AX tree ----
class Node:
    __slots__ = ("indent", "role", "title", "desc", "value", "help", "ident", "actions", "kids")

    def __init__(self, **kw):
        for k, v in kw.items():
            setattr(self, k, v)
        if "kids" not in kw:
            self.kids = []

    def walk(self):
        yield self
        for k in self.kids:
            yield from k.walk()

    def find_title(self, title):
        for n in self.walk():
            if n.title == title or n.desc == title:
                return n
        return None


def dump_text(depth=70):
    """Full AX dump of the diagnostics page (retries the short first paint)."""
    last = ""
    for _ in range(8):
        run([AX, "front", str(PID)])
        time.sleep(0.12)
        r = run([AX, "dump", str(PID), str(depth)])
        if r.returncode != 0:
            raise RuntimeError("ax dump failed %s %s" % (r.returncode, r.stderr))
        last = r.stdout
        if last.count("\n") > 200 and "Daemon Health" in last:
            return last
        time.sleep(0.35)
    return last


def tree(dmp=None):
    dmp = dmp if dmp is not None else dump_text()
    roots, stack = [], []
    for line in dmp.splitlines():
        m = LINE_RE.match(line)
        if not m:
            continue
        n = Node(indent=len(m.group(1)), role=m.group(2), title=m.group(3), desc=m.group(4),
                 value=m.group(5).replace("\\n", "\n").replace("\\t", "\t"),
                 help=m.group(6), ident=m.group(7), actions=m.group(8))
        while stack and stack[-1].indent >= n.indent:
            stack.pop()
        (stack[-1].kids if stack else roots).append(n)
        stack.append(n)
    return roots


def root_of(t):
    return Node(indent=-1, role="ROOT", title="", desc="", value="", help="", ident="",
                actions="", kids=t)


# ------------------------------------------------------------- extractors ----
def kv(section_node):
    out, values = {}, []
    lst = None
    for n in section_node.walk():
        if n is section_node:
            continue
        if n.role == "AXList":
            lst = n
            break
    if lst is not None:
        for grp in lst.kids:
            texts = [x.value for x in grp.walk() if x.role == "AXStaticText" and x.value]
            values.extend(texts)
    for i, v in enumerate(values):
        if i + 1 < len(values):
            out[v] = values[i + 1]
    out["_values"] = values
    return out


def pre_text(section_node, label):
    for n in section_node.walk():
        if n.title == label or n.desc == label:
            for c in n.walk():
                if c.role == "AXStaticText" and c.value.lstrip().startswith("{"):
                    return c.value
    return None


def _rows(table_node):
    rows = []
    for row in table_node.kids:
        if row.role != "AXRow":
            continue
        cells = []
        for cell in row.kids:
            if cell.role != "AXCell":
                continue
            texts = [x.value for x in cell.walk() if x.role == "AXStaticText"]
            cells.append(texts[0] if texts else "")
        rows.append(cells)
    if not rows:
        return [], []
    header, body = rows[0], []
    for r in rows[1:]:
        if len(r) == 1 and r[0] in ("No events replayed yet", "Outbox projection is empty"):
            continue
        if len(r) != len(header):
            continue
        body.append(dict(zip(header, r)))
    return header, body


def table_rows(section_node):
    for n in section_node.walk():
        if n.role == "AXTable":
            return _rows(n)
    return [], []


def table_rows_second(section_node):
    tables = [n for n in section_node.walk() if n.role == "AXTable"]
    if len(tables) < 2:
        return [], []
    return _rows(tables[1])


SECTIONS = {
    "daemon_health": "Daemon Health",
    "database": "Database (diagnostics)",
    "event_outbox": "Event / Outbox (diagnostics)",
    "discovery": "Discovery (diagnostics)",
    "failure_injection": "Failure Injection (diagnostics only)",
    "build_runtime": "Build & Runtime",
}


def snapshot(label, write_file=True):
    dmp = dump_text()
    t = root_of(tree(dmp))
    for _ in range(6):
        if sum(1 for _ in t.walk()) > 200 and t.find_title(SECTIONS["daemon_health"]):
            break
        time.sleep(0.4)
        dmp = dump_text()
        t = root_of(tree(dmp))
    snap = {"timestamp_utc": now(), "label": label, "client_pid": PID,
            "os_daemon_processes": daemon_procs(), "publication": publication()}
    for key, title in SECTIONS.items():
        node = t.find_title(title)
        snap[key] = kv(node) if node is not None else {}
    ev = t.find_title(SECTIONS["event_outbox"])
    if ev is not None:
        snap["event_table_header"], snap["event_rows"] = table_rows(ev)
        snap["outbox_table_header"], snap["outbox_rows"] = table_rows_second(ev)
        snap["event_replay_raw"] = pre_text(ev, "Last event.replay response")
        raw = snap["event_replay_raw"]
        snap["event_replay_json"] = json.loads(raw) if raw and raw.lstrip().startswith("{") else None
        snap["inputs"] = {n.title or n.desc: n.value for n in ev.walk()
                          if n.role == "AXTextField"}
    br = t.find_title(SECTIONS["build_runtime"])
    if br is not None:
        snap["last_ipc_response_raw"] = pre_text(br, "Last IPC response")
        raw = snap["last_ipc_response_raw"]
        snap["last_ipc_response"] = json.loads(raw) if raw and raw.lstrip().startswith("{") else None
    # TASK-I1.1-013 discovery section: outcome line, raw cli.scan JSON and the
    # complete inventory of interactive controls actually present in the AX tree.
    disc = t.find_title(SECTIONS["discovery"])
    if disc is not None:
        snap["discovery_raw"] = pre_text(disc, "Last cli.scan response")
        raw = snap["discovery_raw"]
        snap["discovery_json"] = json.loads(raw) if raw and raw.lstrip().startswith("{") else None
        snap["discovery_outcome"] = disc_walk_outcome(disc)
        snap["discovery_controls"] = sorted({(n.title or n.desc or n.value or n.role)
                                             for n in disc.walk()
                                             if n.role in ("AXButton", "AXTextField", "AXCheckBox",
                                                           "AXRadioButton", "AXPopUpButton",
                                                           "AXComboBox", "AXMenuButton")})
        snap["discovery_tables"] = [len(list(n.walk())) and "AXTable" for n in disc.walk()
                                    if n.role == "AXTable"]
        snap["discovery_ui_inventory"] = {
            role: sorted({(n.title or n.desc or "") for n in disc.walk() if n.role == role})
            for role in ("AXButton", "AXTextField", "AXCheckBox", "AXRadioButton",
                         "AXTable", "AXPopUpButton", "AXComboBox")}
    if write_file:
        safe = re.sub(r"[^A-Za-z0-9._-]", "_", label)
        (EVID / "logs" / ("snapshot-" + safe + ".json")).write_text(
            json.dumps(snap, ensure_ascii=False, indent=2))
    return snap


def disc_walk_outcome(section_node):
    """Read the cli.scan outcome words next to the strong 'cli.scan' label."""
    texts = [n.value for n in section_node.walk()
             if n.role == "AXStaticText" and n.value]
    for i, v in enumerate(texts):
        if v == "cli.scan" and i + 1 < len(texts):
            return texts[i + 1]
    return None


def daemon_procs():
    r = run(["pgrep", "-fl", "--", "--daemon"])
    rows = []
    for line in r.stdout.splitlines():
        m = re.match(r"(\d+)\s+(.*)", line)
        if not m:
            continue
        pid, cmd = int(m.group(1)), m.group(2)
        if "maestro-desktop --daemon" not in cmd:
            continue
        rows.append({"pid": pid, "cmd": cmd})
    return rows


def publication():
    p = RUNTIME / "runtime/daemon.json"
    if not p.exists():
        return {"exists": False}
    raw = p.read_bytes()
    try:
        obj = json.loads(raw)
        if "token" in obj:
            obj["token"] = "[REDACTED]"
    except Exception:
        obj = {"_unparsed": True}
    return {"exists": True, "sha256": hashlib.sha256(raw).hexdigest(), "redacted": obj}


def compact(snap):
    dh = snap.get("daemon_health", {})
    br = snap.get("build_runtime", {})
    ev = snap.get("event_outbox", {})
    ipc = snap.get("last_ipc_response") or {}
    return ("ts={ts} state={state} iid={iid} pid={pid} commit={commit} "
            "ev_cursor={ec} append={ao}/{aeid} next={nc} nevents={ne} outbox={no} "
            "inputs={inp} ipc_cid={icid} cid={cid} daemons={ods} replay={rr}").format(
        ts=snap["timestamp_utc"], state=dh.get("State"), iid=dh.get("Instance ID"),
        pid=dh.get("PID"), commit=br.get("Commit"), ec=ev.get("Event Cursor"),
        ao=ev.get("Last Append Outcome"), aeid=ev.get("Last Append Event ID"),
        nc=ev.get("Next Cursor"), ne=len(snap.get("event_rows") or []),
        no=len(snap.get("outbox_rows") or []), inp=snap.get("inputs"),
        icid=ipc.get("correlation_id"), cid=dh.get("Correlation ID"),
        ods=[p["pid"] for p in snap["os_daemon_processes"]],
        rr=ev.get("Last Replay Result"))


# --------------------------------------------------------------- actuation ---
def press(title):
    r = run([AX, "press", str(PID), title])
    logline("PRESS[%s] exit=%s out=%s err=%s" % (title, r.returncode, r.stdout.strip(), r.stderr.strip()))
    print("PRESS[%s] exit=%s %s" % (title, r.returncode, r.stdout.strip()))
    return r


def menu(item):
    r = run([AX, "menu", str(PID), item])
    logline("MENU[%s] exit=%s out=%s err=%s" % (item, r.returncode, r.stdout.strip(), r.stderr.strip()))
    return r


def focus(field):
    r = run([AX, "focus", str(PID), field])
    logline("FOCUS[%s] exit=%s out=%s" % (field, r.returncode, r.stdout.strip()))
    return r


def value_of(field):
    r = run([AX, "valuedesc", str(PID), field])
    m = re.search(r"VALUE\[.*?\]=\[(.*?)\]", r.stdout)
    return m.group(1) if m else None


def setinput(field, value):
    """Replace a numeric input through real editing commands.

    1. the clipboard carries the digits (local write, no keystroke),
    2. AX focus puts the caret in the field,
    3. the app's own Edit > Select All + Edit > Paste replace the selection,
       which is a genuine input event for React (AXValue writes are ignored by
       the controlled antd Input).
    Returns the AX readback after the paste.
    """
    run(["pbcopy"], input=str(value))
    focus(field)
    time.sleep(0.25)
    menu("Select All")
    time.sleep(0.25)
    menu("Paste")
    time.sleep(0.5)
    got = value_of(field)
    logline("SETINPUT[%s]=%s readback=%s" % (field, value, got))
    print("SETINPUT[%s]=%s readback=%s" % (field, value, got))
    return got


def ensure_page():
    """Guarantee the diagnostics page is fully rendered.

    The very first paint of this WKWebView can settle on the shell only
    (heading + StatusPanel) even though the JS did run; re-entering the route
    with the sidebar button rebuilds the page. A real GUI action, not a reload.
    """
    dmp = dump_text()
    if "Event / Outbox (diagnostics)" in dmp and "Replay events" in dmp:
        return dmp
    note("PAGE_SHORT_RENDER lines=%d -> re-entering Dev / Diagnostics" % dmp.count("\n"))
    press("运行队列")
    time.sleep(1.2)
    press("Dev / Diagnostics")
    time.sleep(1.6)
    dmp = dump_text()
    note("PAGE_AFTER_REENTER lines=%d" % dmp.count("\n"))
    return dmp


def win_id():
    r = run([AX, "winid", str(PID)])
    m = re.search(r"WINDOW_ID (\d+)", r.stdout)
    return m.group(1) if m else None


def into_value(text):
    r = run([AX, "intoval", str(PID), text])
    logline("INTOVAL[%s] rc=%s %s" % (text, r.returncode, r.stdout.strip()))
    return r


def shot(name, at_title=None, at_value=None):
    """Capture the window, optionally after an AXScrollToVisible scroll."""
    run([AX, "front", str(PID)])
    if at_title is not None:
        r = run([AX, "into", str(PID), at_title])
        logline("INTO[%s] rc=%s %s" % (at_title, r.returncode, r.stdout.strip()))
    if at_value is not None:
        into_value(at_value)
    if at_title is not None or at_value is not None:
        time.sleep(0.5)
    time.sleep(0.3)
    p = EVID / "screenshots" / (name + ".png")
    wid = win_id()
    r = run(["/usr/sbin/screencapture", "-x", "-o", "-l", wid, str(p)]) if wid else None
    if r is None or r.returncode != 0 or not p.exists() or p.stat().st_size < 5000:
        run(["/usr/sbin/screencapture", "-x", str(p)])
    logline("SHOT %s bytes=%s" % (p.name, p.stat().st_size if p.exists() else -1))
    print("SHOT %s bytes=%s" % (p.name, p.stat().st_size if p.exists() else -1))
    return p


def note(text):
    logline("NOTE " + text)
    print("NOTE " + text)


def step(scenario, step_id, action, expected, snap, screenshot, ok, extra=""):
    rec = {"timestamp_utc": snap["timestamp_utc"], "scenario_id": scenario, "step_id": step_id,
           "action": action, "expected": expected, "actual": compact(snap),
           "actual_extra": extra, "result": "PASS" if ok else "FAIL",
           "screenshot": str(screenshot) if screenshot else None,
           "snapshot": "logs/snapshot-%s.json" % re.sub(r"[^A-Za-z0-9._-]", "_", snap["label"])}
    with (EVID / "logs/scenario-steps.ndjson").open("a") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print("%s %s %s :: %s" % (step_id, rec["result"], action, rec["actual"]))
    return rec


def wait_for(pred, label_prefix, timeout=15, interval=0.7):
    end = time.time() + timeout
    snap = None
    while time.time() < end:
        time.sleep(interval)
        snap = snapshot(label_prefix + "-poll")
        if pred(snap):
            return snap
    return snap or snapshot(label_prefix + "-timeout")


def replay(after, limit=None, label=None):
    """Drive Replay events through the GUI with a real numeric input."""
    if limit is not None and setinput("Replay limit", limit) != str(limit):
        note("LIMIT_INPUT_FAILED wanted=%s" % limit)
    if after is not None:
        got = setinput("After cursor", after)
        if got != str(after):
            note("AFTER_INPUT_FAILED wanted=%s got=%s" % (after, got))
    press("Replay events")
    time.sleep(1.6)
    return snapshot(label or ("replay-after-%s" % after))
