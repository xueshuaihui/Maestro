"""Shared helpers for the TASK-I1.1-017 independent client verification round.

Observation channels:
  * renderer DOM via CDP (cdpfast.py + dbstate.js) = exact rendered text
  * UIA (dbread.py) = real control geometry for real mouse input
  * GDI screenshots (shotpy.py)
Actions are real hardware mouse events on the real Tauri window.
"""
import ctypes
import ctypes.wintypes as wt
import json
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import cdpfast  # noqa: E402
import shotpy  # noqa: E402
import vlib  # noqa: E402
import winctrl  # noqa: E402

ROUND = os.path.dirname(HERE)
UIA_DIR = vlib.UIA_DIR
SHOT_DIR = vlib.SHOT_DIR
LOG_DIR = vlib.LOG_DIR
SCEN_DIR = vlib.SCEN_DIR
PROC_DIR = os.path.join(ROUND, "process")
for d in (UIA_DIR, SHOT_DIR, LOG_DIR, SCEN_DIR, PROC_DIR):
    os.makedirs(d, exist_ok=True)

LOG_PATH = vlib.LOG_PATH
PROFILE = r"C:\Users\xuesh\AppData\Local\local.maestro.desktop"
RUNTIME_JSON = os.path.join(PROFILE, "runtime", "daemon.json")
JS_PATH = os.path.join(HERE, "dbstate.js")
CID_RE = re.compile(r"cid-[0-9a-f]{8,}-[0-9a-f]+")


def utc():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def dom(tag, save=True):
    js = open(JS_PATH, encoding="utf-8").read()
    t0 = time.time()
    val = cdpfast.evaluate(js)
    val["_cdp_ms"] = int((time.time() - t0) * 1000)
    if save:
        with open(os.path.join(UIA_DIR, "cdp-%s.json" % tag), "w", encoding="utf-8") as fh:
            json.dump(val, fh, ensure_ascii=False, indent=1)
    return val


def section(state, name):
    return (state.get("sections") or {}).get(name) or {}


def rows(state, name):
    return {r[0]: r[1] for r in (section(state, name).get("rows") or []) if len(r) >= 2}


def health(state):
    return rows(state, "Daemon Health")


def build_rows(state):
    return rows(state, "Build & Runtime")


def health_line(state):
    ps = section(state, "Daemon Health").get("ps") or []
    return ps[0] if ps else ""


def raw_json_text(state):
    pres = section(state, "Build & Runtime").get("pres") or []
    return pres[0] if pres else ""


def raw_json(state):
    txt = raw_json_text(state)
    try:
        return json.loads(txt)
    except Exception:
        return None


def shot(tag, wait=0.25):
    return vlib.shot(tag, wait=wait)


def click(name, types=("ButtonControl",), wait=0.35):
    return vlib.click(name, types=types, wait=wait)


def save_json(relpath, payload):
    path = os.path.join(ROUND, relpath)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    return path


def scroll_top(rounds=14):
    """Real wheel events back to the top of the Diagnostics page."""
    vlib._scroll(rounds, down=False)
    time.sleep(0.2)
    return {"scrollY": (dom("scroll-top", save=False) or {}).get("scrollY")}


def focus_section(aria, lo=60, hi=110, max_rounds=40):
    """Real wheel events until the named section sits just below the app header,
    so a screenshot shows every row of that block."""
    js = ("(()=>{const s=document.querySelector('section[aria-label=\"%s\"]');"
          "if(!s)return null;const r=s.getBoundingClientRect();"
          "return {top:Math.round(r.top),bottom:Math.round(r.bottom),vh:window.innerHeight,"
          "scrollY:Math.round(window.scrollY)}})()" % aria)
    m = None
    for _ in range(max_rounds):
        m = cdpfast.evaluate(js)
        if not m:
            raise RuntimeError("section not found: %s" % aria)
        if lo <= m["top"] <= hi:
            return m
        steps = max(1, min(10, abs(m["top"]) // 90 + 1))
        vlib._scroll(steps, down=m["top"] > (lo + hi) // 2)
        time.sleep(0.25)
    return m


def focus_health():
    return focus_section("Daemon Health")


# ---------------------------------------------------------------------------
# OS process table (pure Win32 ctypes: no wmic, no PowerShell dependency)
# ---------------------------------------------------------------------------

TH32CS_SNAPPROCESS = 0x00000002


class PROCESSENTRY32(ctypes.Structure):
    _fields_ = [
        ("dwSize", wt.DWORD),
        ("cntUsage", wt.DWORD),
        ("th32ProcessID", wt.DWORD),
        ("th32DefaultHeapID", ctypes.POINTER(ctypes.c_ulong)),
        ("th32ModuleID", wt.DWORD),
        ("cntThreads", wt.DWORD),
        ("th32ParentProcessID", wt.DWORD),
        ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", wt.DWORD),
        ("szExeFile", ctypes.c_char * 260),
    ]


def proc_table():
    k32 = ctypes.windll.kernel32
    snap = k32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    out = []
    if snap == ctypes.c_void_p(-1).value:
        return out
    entry = PROCESSENTRY32()
    entry.dwSize = ctypes.sizeof(PROCESSENTRY32)
    ok = k32.Process32First(snap, ctypes.byref(entry))
    while ok:
        out.append({
            "pid": int(entry.th32ProcessID),
            "parent_pid": int(entry.th32ParentProcessID),
            "exe": entry.szExeFile.decode("mbcs", "replace"),
            "threads": int(entry.cntThreads),
        })
        ok = k32.Process32Next(snap, ctypes.byref(entry))
    k32.CloseHandle(snap)
    return out


def maestro_procs():
    return [p for p in proc_table()
            if p["exe"].lower() in ("maestro-desktop.exe", "maestro-daemon.exe")]


def tasklist(name):
    r = subprocess.run(["tasklist", "/FI", "IMAGENAME eq %s" % name, "/FO", "CSV", "/NH"],
                       capture_output=True, text=True, encoding="mbcs", errors="replace")
    return [ln for ln in (r.stdout or "").splitlines() if ln.strip() and "INFO" not in ln.upper()]


def tasklist_all():
    out = {}
    for name in ("maestro-desktop.exe", "maestro-daemon.exe"):
        out[name] = tasklist(name)
    return out


def publication():
    if not os.path.exists(RUNTIME_JSON):
        return {"exists": False}
    raw = open(RUNTIME_JSON, "rb").read()
    import hashlib
    try:
        doc = json.loads(raw.decode("utf-8"))
    except Exception:
        doc = None
    return {"exists": True, "path": RUNTIME_JSON,
            "sha256": hashlib.sha256(raw).hexdigest(),
            "bytes": len(raw), "doc": doc}


def redact(doc):
    if isinstance(doc, dict):
        out = {}
        for k, v in doc.items():
            if k.lower() in ("token", "secret", "password", "api_key"):
                out[k] = "[REDACTED]"
            else:
                out[k] = redact(v)
        return out
    if isinstance(doc, list):
        return [redact(v) for v in doc]
    return doc


def log_size():
    return os.path.getsize(LOG_PATH) if os.path.exists(LOG_PATH) else 0


def log_since(offset):
    if not os.path.exists(LOG_PATH):
        return []
    with open(LOG_PATH, "rb") as fh:
        fh.seek(offset)
        return [ln for ln in fh.read().decode("utf-8", "replace").splitlines() if ln.strip()]


def log_all():
    if not os.path.exists(LOG_PATH):
        return []
    return [ln for ln in open(LOG_PATH, "rb").read().decode("utf-8", "replace").splitlines()
            if ln.strip()]


def wait_renderer(timeout=60):
    """Assert a real WebView2 renderer child process exists (host launch gate)."""
    deadline = time.time() + timeout
    seen = []
    while time.time() < deadline:
        seen = proc_table()
        for p in seen:
            if p["exe"].lower() == "msedgewebview2.exe":
                return True, [q for q in seen if q["exe"].lower() == "msedgewebview2.exe"]
        time.sleep(1.0)
    return False, [q for q in seen if q["exe"].lower() == "msedgewebview2.exe"]
