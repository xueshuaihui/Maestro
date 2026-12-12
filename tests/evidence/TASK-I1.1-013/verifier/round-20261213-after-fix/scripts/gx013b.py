#!/usr/bin/env python3
"""Shared AX driver for the TASK-I1.1-013 after-fix verifier round (4ffb8bd0).

Reuses the round-20261213-final method: AXUIElement reads, AXPress on real
controls, clipboard + the app's own Edit menu for text input. No mock, no
IPC client, no CLI, no CGEventPost.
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
RUNTIME = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop"
HEAD = "4ffb8bd003f44572904de1879c8fffb7d55a9427"

LINE_RE = re.compile(
    r"^(\s*)(AX\w+) T=\[(.*?)\] D=\[(.*?)\] V=\[(.*?)\] H=\[(.*?)\] ID=\[(.*?)\] A=\[(.*?)\]\s*$")

STEPS_PATH = EVID / "logs/scenario-steps.ndjson"


def now():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def logline(text):
    with (EVID / "logs/actions.log").open("a") as f:
        f.write("%s %s\n" % (now(), text))


def client_pid():
    return int((EVID / "logs/client-pid.txt").read_text().strip())


PID = client_pid()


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


def dump_text(depth=80):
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


SECTIONS = {
    "daemon_health": "Daemon Health",
    "database": "Database (diagnostics)",
    "event_outbox": "Event / Outbox (diagnostics)",
    "discovery": "Discovery (diagnostics)",
    "failure_injection": "Failure Injection (diagnostics only)",
    "build_runtime": "Build & Runtime",
}


# ------------------------------------------------------------- extractors ----
def static_texts(section_node):
    return [(n.title, n.desc, n.value) for n in section_node.walk()
            if n.role == "AXStaticText" and n.value]


def label_value(section_node, label):
    """Value of the static text that follows `label` inside the section."""
    vals = [v for (_t, _d, v) in static_texts(section_node)]
    for i, v in enumerate(vals):
        if v == label and i + 1 < len(vals):
            return vals[i + 1]
    return None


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
        if len(r) != len(header):
            continue
        body.append(dict(zip(header, r)))
    return header, body


def tables(section_node):
    return [n for n in section_node.walk() if n.role == "AXTable"]


def table_nth(section_node, idx):
    ts = tables(section_node)
    if len(ts) <= idx:
        return [], []
    return _rows(ts[idx])


def radios(section_node):
    out = {}
    for n in section_node.walk():
        if n.role == "AXRadioButton":
            key = n.title or n.desc or n.ident
            # antd Radio exposes checked state through AXValue/AXMenuItemMarkChar
            out[key] = {"value": n.value, "help": n.help, "actions": n.actions}
    return out


def textfields(section_node):
    return { (n.title or n.desc): n.value for n in section_node.walk()
             if n.role == "AXTextField" }


def checkboxes(section_node):
    return [ (n.title or n.desc, n.value) for n in section_node.walk()
             if n.role == "AXCheckBox" ]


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
        snap[key + "_present"] = node is not None
        if node is None:
            continue
        snap[key] = {"labels": {v: label_value(node, v) for v in
                                ("State", "DB State", "Schema Version", "Event Cursor",
                                 "Next Cursor", "Commit", "Contract Version", "Data Source",
                                 "Mock Mode", "Build ID", "App", "Version")}}
        if key == "build_runtime":
            raw = pre_text(node, "Last IPC response")
            snap["last_ipc_response_raw"] = raw
            snap["last_ipc_response"] = json.loads(raw) if raw and raw.lstrip().startswith("{") else None
        if key == "event_outbox":
            raw = pre_text(node, "Last event.replay response")
            snap["event_replay_raw"] = raw
            snap["event_replay_json"] = json.loads(raw) if raw and raw.lstrip().startswith("{") else None
            snap["inputs"] = textfields(node)
            hdr, body = table_nth(node, 0)
            snap["event_table_header"], snap["event_rows"] = hdr, body
        if key == "discovery":
            raw = pre_text(node, "Last cli.scan response")
            snap["discovery_raw"] = raw
            snap["discovery_json"] = json.loads(raw) if raw and raw.lstrip().startswith("{") else None
            snap["discovery_counters"] = {lab: label_value(node, lab) for lab in (
                "CLI Discovered Count", "Agent Clients Discovered Count",
                "Unclassified Candidates", "Failed Providers Count",
                "Agent Clients Listed", "CLI Installations Listed")}
            snap["discovery_radios"] = radios(node)
            snap["discovery_inputs"] = textfields(node)
            snap["discovery_checkboxes"] = checkboxes(node)
            snap["discovery_controls"] = sorted({(n.title or n.desc or n.value or n.role)
                                                 for n in node.walk()
                                                 if n.role in ("AXButton", "AXTextField",
                                                               "AXCheckBox", "AXRadioButton",
                                                               "AXPopUpButton", "AXComboBox")})
            for ti, name in ((0, "provider_table"), (1, "agent_client_table"), (2, "cli_table")):
                hdr, body = table_nth(node, ti)
                snap[name + "_header"], snap[name + "_rows"] = hdr, body
    if write_file:
        safe = re.sub(r"[^A-Za-z0-9._-]", "_", label)
        (EVID / "logs" / ("snapshot-" + safe + ".json")).write_text(
            json.dumps(snap, ensure_ascii=False, indent=2))
    return snap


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
    """Replace input content through real editing commands (clipboard+menu)."""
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
           "action": action, "expected": expected, "actual": {"result_detail": extra},
           "result": "PASS" if ok else "FAIL",
           "screenshot": str(screenshot) if screenshot else None,
           "snapshot": "logs/snapshot-%s.json" % re.sub(r"[^A-Za-z0-9._-]", "_", snap["label"])}
    with STEPS_PATH.open("a") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print("%s %s :: %s" % (step_id, rec["result"], action))
    return rec


def wait_for(pred, label_prefix, timeout=20, interval=0.8):
    end = time.time() + timeout
    snap = None
    while time.time() < end:
        time.sleep(interval)
        snap = snapshot(label_prefix + "-poll", write_file=False)
        if pred(snap):
            snap = snapshot(label_prefix + "-poll")
            return snap
    snap = snapshot(label_prefix + "-timeout")
    return snap


def scan(section_snap):
    return section_snap.get("discovery_json") or {}


def counters(snap):
    return snap.get("discovery_counters") or {}


def scrollfind(needle, maxtries=16):
    r = run([AX, "scrollfind", str(PID), needle, str(maxtries)])
    logline("SCROLLFIND[%s] rc=%s out=%s" % (needle, r.returncode, r.stdout.strip()))
    return r.returncode == 0 and not r.stdout.startswith("NOT_FOUND")


def press_scrolled(title, tries=4):
    """Press a control that may be outside the AX visible tree: scroll to it first."""
    for i in range(tries):
        if i:
            scrollfind(title)
        r = press(title)
        if r.returncode == 0:
            return r
        time.sleep(0.8)
    return r


def replay(after, limit=None, label=None):
    scrollfind("Replay events")
    time.sleep(0.4)
    if limit is not None:
        got = setinput("Replay limit", limit)
        if got != str(limit):
            note("LIMIT_INPUT_FAILED wanted=%s got=%s" % (limit, got))
    if after is not None:
        got = setinput("After cursor", after)
        if got != str(after):
            note("AFTER_INPUT_FAILED wanted=%s got=%s" % (after, got))
    press_scrolled("Replay events")
    time.sleep(1.8)
    return snapshot(label or ("replay-after-%s" % after))
