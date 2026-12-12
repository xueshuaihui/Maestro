#!/usr/bin/env python3
"""Independent G-CLIENT driver for TASK-I1.1-006 (AC-01/AC-02/AC-03).

Reads the real Maestro Desktop Client through AXUIElement and actuates real
controls with AXPress / AXValue writes. No IPC client, no CLI, no mock drives a
scenario step: every value recorded here is what the GUI rendered after a real
click on a real button.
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
AX = "/tmp/axgui006"
PID = int((EVID / "logs/client-pid.txt").read_text().strip())
RUNTIME = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop"
SCROLL_MIN, SCROLL_MAX = 0.0, 1.0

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


def dump_text():
    """Full AX dump of the diagnostics page.

    WKWebView occasionally answers with the collapsed shell tree (headings only)
    right after the window is raised; retry until the page sections are present.
    """
    last = ""
    for _ in range(8):
        run([AX, "front", str(PID)])
        time.sleep(0.12)
        r = run([AX, "dump", str(PID), "70"])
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
    """label/value pairs of the antd <dl class=maestro-kv> inside a section."""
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


def table_rows(section_node):
    tbl = None
    for n in section_node.walk():
        if n.role == "AXTable":
            tbl = n
            break
    if tbl is None:
        return [], []
    rows = []
    for row in tbl.kids:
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
    header = rows[0]
    body = []
    for r in rows[1:]:
        if len(r) == 1 and r[0] in ("No events replayed yet", "Outbox projection is empty"):
            continue
        if len(r) != len(header):
            continue
        body.append(dict(zip(header, r)))
    return header, body


# ------------------------------------------------------------------ state ----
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
        if "--runtime-dir" in cmd and "/tmp/" in cmd:
            continue
        rows.append({"pid": pid, "cmd": cmd})
    return rows


def publication():
    p = RUNTIME / "daemon.json"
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


SECTIONS = {
    "daemon_health": "Daemon Health",
    "database": "Database (diagnostics)",
    "event_outbox": "Event / Outbox (diagnostics)",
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
            "os_daemon_processes": daemon_procs(), "publication": publication(),
            "scroll_fraction": current_scroll()}
    for key, title in SECTIONS.items():
        node = t.find_title(title)
        snap[key] = kv(node) if node is not None else {}
    ev = t.find_title(SECTIONS["event_outbox"])
    if ev is not None:
        snap["event_table_header"], snap["event_rows"] = table_rows(ev)
        snap["outbox_table_header"], snap["outbox_rows"] = table_rows_second(ev)
        snap["event_replay_raw"] = pre_text(ev, "Last event.replay response")
        ipc = pre_text(ev, "Last event.replay response")
        snap["event_replay_json"] = json.loads(ipc) if ipc and ipc.lstrip().startswith("{") else None
    br = t.find_title(SECTIONS["build_runtime"])
    if br is not None:
        snap["last_ipc_response_raw"] = pre_text(br, "Last IPC response")
        raw = snap["last_ipc_response_raw"]
        snap["last_ipc_response"] = json.loads(raw) if raw and raw.lstrip().startswith("{") else None
    if write_file:
        safe = re.sub(r"[^A-Za-z0-9._-]", "_", label)
        (EVID / "logs" / ("snapshot-" + safe + ".json")).write_text(
            json.dumps(snap, ensure_ascii=False, indent=2))
    return snap


def table_rows_second(section_node):
    tables = [n for n in section_node.walk() if n.role == "AXTable"]
    if len(tables) < 2:
        return [], []
    node = tables[1]
    rows = []
    for row in node.kids:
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
    header = rows[0]
    body = [dict(zip(header, r)) for r in rows[1:]
            if len(r) == len(header) and r[0] not in ("Outbox projection is empty",)]
    return header, body


def current_scroll():
    for line in dump_text().splitlines():
        if "AXScrollBar" in line:
            m = re.search(r"V=\[(.*?)\]", line)
            if m:
                try:
                    return float(m.group(1))
                except ValueError:
                    return None
    return None


def compact(snap):
    dh = snap.get("daemon_health", {})
    br = snap.get("build_runtime", {})
    ev = snap.get("event_outbox", {})
    ipc = snap.get("last_ipc_response") or {}
    return ("ts={ts} state={state} iid={iid} pid={pid} db={db} commit={commit} "
            "ev_cursor={ec} append={ao}/{aeid} next={nc} nevents={ne} outbox={no} "
            "ipc_cid={icid} cid={cid} daemons={ods}").format(
        ts=snap["timestamp_utc"], state=dh.get("State"), iid=dh.get("Instance ID"),
        pid=dh.get("PID"), db=dh.get("DB State"), commit=br.get("Commit"),
        ec=ev.get("Event Cursor"), ao=ev.get("Last Append Outcome"),
        aeid=ev.get("Last Append Event ID"), nc=ev.get("Next Cursor"),
        ne=len(snap.get("event_rows") or []), no=len(snap.get("outbox_rows") or []),
        icid=ipc.get("correlation_id"), cid=dh.get("Correlation ID"),
        ods=[p["pid"] for p in snap["os_daemon_processes"]])


# --------------------------------------------------------------- actuation ---
def press(title):
    r = run([AX, "press", str(PID), title])
    logline("PRESS[%s] exit=%s out=%s err=%s" % (title, r.returncode, r.stdout.strip(), r.stderr.strip()))
    print("PRESS[%s] exit=%s %s" % (title, r.returncode, r.stdout.strip()))
    return r


def setvalue(field, value):
    r = run([AX, "setvalue", str(PID), field, str(value)])
    logline("SETVALUE[%s]=%s exit=%s out=%s" % (field, value, r.returncode, r.stdout.strip()))
    print("SETVALUE[%s]=%s exit=%s %s" % (field, value, r.returncode, r.stdout.strip()))
    return r


def front():
    return run([AX, "front", str(PID)])


def scroll_to(fraction):
    r = run([AX, "scroll", str(PID), "%.3f" % fraction])
    return r.stdout.strip()


def rect(title):
    r = run([AX, "rect", str(PID), title])
    m = re.search(r"x=(-?\d+) y=(-?\d+) w=(\d+) h=(\d+)", r.stdout)
    if not m:
        return None
    return {"x": int(m.group(1)), "y": int(m.group(2)), "w": int(m.group(3)), "h": int(m.group(4))}


def focus_section(title, top=170, bottom=860):
    """Scroll (AXScrollBar value, a real AX write) until the section heading is
    inside the visible window band, by bisection on the scroll fraction."""
    p = rect(title)
    if p is None:
        return None
    if top <= p["y"] <= bottom:
        return p
    lo, hi = SCROLL_MIN, SCROLL_MAX
    for _ in range(14):
        mid = (lo + hi) / 2.0
        scroll_to(mid)
        time.sleep(0.1)
        p = rect(title)
        if p is None:
            return None
        if top <= p["y"] <= bottom:
            return p
        if p["y"] > bottom:
            lo = mid
        else:
            hi = mid
    return rect(title)


def page(n):
    r = run([AX, "page", str(PID), str(int(n))])
    return r.stdout.strip()


def scroll_top():
    # AX page actions: WKWebView clamps at the document top.
    page(-12)
    time.sleep(0.15)


def settext(field, value):
    """Replace an input's text through the AX text-editing attributes."""
    r = run([AX, "settext", str(PID), field, str(value)])
    logline("SETTEXT[%s]=%s exit=%s out=%s err=%s" % (field, value, r.returncode,
                                                      r.stdout.strip(), r.stderr.strip()))
    print("SETTEXT[%s]=%s exit=%s %s" % (field, value, r.returncode, r.stdout.strip()))
    return r


def into(title):
    r = run([AX, "into", str(PID), title])
    return r.stdout.strip()


def shot_section(name, title, pages=None):
    """Screenshot with the named section scrolled into view (AXScrollToVisible)."""
    front()
    into(title)
    time.sleep(0.35)
    return shot(name)


def shot_at(name, pages=0):
    """Screenshot of the window with the document scrolled `pages` pages down."""
    scroll_top()
    if pages:
        page(pages)
    time.sleep(0.3)
    return shot(name)


def win_id():
    r = run([AX, "winid", str(PID)])
    m = re.search(r"WINDOW_ID (\d+)", r.stdout)
    return m.group(1) if m else None


def shot(name, focus=None):
    front()
    if focus:
        focus_section(focus)
        time.sleep(0.25)
    time.sleep(0.35)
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


if __name__ == "__main__":
    import sys
    cmd = sys.argv[1]
    if cmd == "compact":
        print(compact(snapshot("transient", write_file=False)))
    elif cmd == "snapshot":
        print(compact(snapshot(sys.argv[2] if len(sys.argv) > 2 else "manual")))
    elif cmd == "press":
        sys.exit(0 if press(sys.argv[2]).returncode == 0 else 1)
    elif cmd == "setvalue":
        sys.exit(0 if setvalue(sys.argv[2], sys.argv[3]).returncode == 0 else 1)
    elif cmd == "shot":
        shot(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None)
    elif cmd == "focus":
        print(focus_section(sys.argv[2]))
    elif cmd == "rect":
        print(rect(sys.argv[2]))
    elif cmd == "procs":
        print(json.dumps(daemon_procs(), indent=2))
    else:
        print("unknown", cmd)
        sys.exit(2)
