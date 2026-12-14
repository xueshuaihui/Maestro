"""Shared primitives for the TASK-I1.1-016 independent client verification.

Observation channels:
  * WebView2 renderer DOM via CDP (`dbstate.js` -> exact rendered text/state)
  * UIA (`dbread.py` -> real control geometry, used for real mouse input)
  * GDI screenshots (`shotpy.py`)
Actions are real hardware mouse events (SetCursorPos + mouse_event) on the real
Tauri window; nothing here calls the Tauri IPC directly.
"""
import ctypes
import ctypes.wintypes as wt
import json
import os
import subprocess
import sys
import time

import uiautomation as auto

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import shotpy  # noqa: E402
import winctrl  # noqa: E402

ROUND = os.path.dirname(HERE)
UIA_DIR = os.path.join(ROUND, "uia")
SHOT_DIR = os.path.join(ROUND, "screenshots")
LOG_DIR = os.path.join(ROUND, "logs")
SCEN_DIR = os.path.join(ROUND, "scenarios")
for d in (UIA_DIR, SHOT_DIR, LOG_DIR, SCEN_DIR):
    os.makedirs(d, exist_ok=True)

LOG_PATH = os.path.join(LOG_DIR, "client-stdout.log")
CDP_PORT = "9222"
PS1 = os.path.join(HERE, "cdp-eval.ps1")
JS = os.path.join(HERE, "dbstate.js")
user32 = ctypes.windll.user32

TEXT_FIELDS = {
    "State Matrix", "Daemon Health", "Database (diagnostics)",
    "Failure Injection (diagnostics only)", "Build & Runtime",
}


def utc():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def epoch_ms():
    return int(time.time() * 1000)


def sleep(seconds):
    time.sleep(seconds)


# ---------------------------------------------------------------------------
# observation
# ---------------------------------------------------------------------------

def uia(tag):
    out = os.path.join(UIA_DIR, tag + ".json")
    r = subprocess.run(
        [sys.executable, os.path.join(HERE, "dbread.py"), out],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=180, cwd=HERE,
    )
    summary = {}
    try:
        summary = json.loads((r.stdout or "").strip().splitlines()[-1])
    except Exception:
        summary = {"raw_stdout": (r.stdout or "")[-2000:], "stderr": (r.stderr or "")[-2000:]}
    summary["out"] = out
    summary["returncode"] = r.returncode
    return summary


def cdp(tag, timeout=120):
    out = os.path.join(UIA_DIR, "cdp-" + tag + ".json")
    r = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
         "-File", PS1, "-Out", out, "-Port", CDP_PORT, "-JsFile", JS],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout, cwd=HERE,
    )
    if r.returncode != 0 or not os.path.exists(out):
        raise RuntimeError(
            "CDP read failed rc=%s stderr=%s stdout=%s" %
            (r.returncode, (r.stderr or "")[-800:], (r.stdout or "")[-800:]))
    with open(out, "r", encoding="utf-8-sig") as fh:
        data = json.load(fh)
    data["_out"] = out
    return data


def db_section(state):
    return state["sections"].get("Database (diagnostics)", {})


def inj_section(state):
    return state["sections"].get("Failure Injection (diagnostics only)", {})


def rows(section):
    return {r[0]: r[1] for r in (section.get("rows") or [])}


def buttons(section):
    return {b["text"]: b for b in (section.get("buttons") or [])}


def checkbox(section, text):
    for c in section.get("checkboxes") or []:
        if c["text"] == text:
            return c
    return None


def shot(tag, wait=0.3):
    time.sleep(wait)
    win = winctrl.get_window()
    r = win.BoundingRectangle
    raw, w, h = shotpy.capture(r.left, r.top, r.right - r.left, r.bottom - r.top)
    path = os.path.join(SHOT_DIR, tag + ".png")
    shotpy.write_png(path, raw, w, h)
    return {"path": path, "width": w, "height": h}


# ---------------------------------------------------------------------------
# geometry / real input
# ---------------------------------------------------------------------------

def client_rect():
    h = winctrl.hwnd()
    client = wt.RECT()
    user32.GetClientRect(h, ctypes.byref(client))
    origin = wt.POINT(0, 0)
    user32.ClientToScreen(h, ctypes.byref(origin))
    return (origin.x, origin.y, origin.x + client.right, origin.y + client.bottom), h


def find_control(name, types=("ButtonControl", "CheckBoxControl", "RadioButtonControl")):
    out = os.path.join(UIA_DIR, "_lookup.json")
    r = subprocess.run(
        [sys.executable, "-c",
         "import sys,json,dbread;c,d=dbread.find_control(%r,%r);"
         "print(json.dumps({'control':c,'ok':d.get('ok')}))" % (name, list(types))],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=180, cwd=HERE,
    )
    try:
        return json.loads((r.stdout or "").strip().splitlines()[-1])
    except Exception:
        return {"control": None, "ok": False,
                "stderr": (r.stderr or "")[-1000:]}


def _scroll(times, down=True, at=None):
    c, h = client_rect()
    if at is None:
        at = ((c[0] + c[2]) // 2, (c[1] + c[3]) // 2)
    user32.SetForegroundWindow(h)
    auto.SetCursorPos(at[0], at[1])
    time.sleep(0.2)
    for _ in range(times):
        if down:
            auto.WheelDown(waitTime=0.12)
        else:
            auto.WheelUp(waitTime=0.12)
        time.sleep(0.12)


def ensure_visible(name, types=("ButtonControl", "CheckBoxControl", "RadioButtonControl"),
                   max_rounds=40):
    """Scroll with real wheel events until the control rect is fully inside the
    window client area. Returns {control, rect, scrolls} or raises."""
    c_rect, h = client_rect()
    top, bottom = c_rect[1], c_rect[3]
    scrolls = []
    for _ in range(max_rounds):
        found = find_control(name, types)
        c = found.get("control")
        if c is None:
            raise RuntimeError("control not found: %r (ok=%r)" % (name, found.get("ok")))
        rect = c["rect"]
        if rect[1] >= top + 2 and rect[3] <= bottom - 2:
            return {"control": c, "rect": rect, "scrolls": scrolls}
        if rect[1] < top:
            steps = max(1, min(8, (top - rect[1]) // 90 + 1))
            _scroll(steps, down=False)
            scrolls.append({"dir": "up", "steps": steps})
        else:
            steps = max(1, min(8, (rect[3] - bottom) // 90 + 2))
            _scroll(steps, down=True)
            scrolls.append({"dir": "down", "steps": steps})
        time.sleep(0.35)
    raise RuntimeError("control never became fully visible: %r last=%r" % (name, rect))


def click(name, types=("ButtonControl", "CheckBoxControl", "RadioButtonControl"), wait=1.0):
    meta = ensure_visible(name, types)
    r = meta["rect"]
    x, y = (r[0] + r[2]) // 2, (r[1] + r[3]) // 2
    _, h = client_rect()
    user32.SetForegroundWindow(h)
    time.sleep(0.25)
    clicked = {"control": name, "type": meta["control"]["type"], "rect": r,
               "point": [x, y], "scrolls": meta["scrolls"],
               "at_utc": utc(), "at_ms": epoch_ms()}
    auto.Click(x, y, waitTime=0.05)
    time.sleep(wait)
    return clicked


def wheel(times, down=True):
    before = cdp_safe_scroll()
    _scroll(times, down=down)
    return {"times": times, "down": down, "scrollY_before": before}


def cdp_safe_scroll():
    try:
        return cdp("scroll-probe")["scrollY"]
    except Exception:
        return None


# ---------------------------------------------------------------------------
# log helpers
# ---------------------------------------------------------------------------

def log_offset():
    return os.path.getsize(LOG_PATH) if os.path.exists(LOG_PATH) else 0


def log_since(offset):
    if not os.path.exists(LOG_PATH):
        return []
    with open(LOG_PATH, "rb") as fh:
        fh.seek(offset)
        chunk = fh.read()
    return [ln for ln in chunk.decode("utf-8", "replace").splitlines() if ln.strip()]


def log_wait_for(needle, since_offset, timeout=30.0, poll=0.4):
    deadline = time.time() + timeout
    while time.time() < deadline:
        lines = log_since(since_offset)
        if any(needle in ln for ln in lines):
            return lines
        time.sleep(poll)
    return log_since(since_offset)


# ---------------------------------------------------------------------------
# waits
# ---------------------------------------------------------------------------

def wait_until(predicate, timeout=30.0, poll=0.5, tag="wait"):
    """Poll the rendered renderer state; return (state, last_error)."""
    deadline = time.time() + timeout
    last = None
    last_err = None
    while time.time() < deadline:
        try:
            last = cdp(tag)
            if predicate(last):
                return last, None
        except Exception as exc:  # renderer busy / CDP mid-navigation
            last_err = str(exc)
        time.sleep(poll)
    return last, last_err or "timeout"


def db_fields(state):
    return rows(db_section(state))


def inj_fields(state):
    return rows(inj_section(state))


def outcome_line(state):
    """The rendered `Last DB Result` line, without its status glyph."""
    for p in db_section(state).get("ps") or []:
        marker = "Last DB Result"
        if marker in p:
            idx = p.index(marker) + len(marker)
            return p[idx:].strip()
    return ""


def error_line(state):
    for p in db_section(state).get("ps") or []:
        if "Last DB error:" in p:
            idx = p.index("Last DB error:")
            return p[idx:].strip()
    return ""


def parse_kv(text):
    out = {}
    for token in text.split():
        if "=" in token:
            key, _, value = token.partition("=")
            out[key] = value
    return out


def backup_rows(state):
    return db_section(state).get("table") or []


def backup_count_from_table(state):
    return len(backup_rows(state))


def wait_db_outcome(prefix, timeout=30.0, tag="wait-outcome"):
    def pred(st):
        line = outcome_line(st)
        return line.startswith(prefix) or (" " + prefix) in (" " + line)
    return wait_until(pred, timeout=timeout, tag=tag)

