"""Shared UIA helpers for the TASK-I1.1-002 client gate (GDI screenshots only)."""
from __future__ import annotations

import json
import time
from pathlib import Path

import uiautomation as auto


EVIDENCE = Path(__file__).resolve().parents[1]
LOGS = EVIDENCE / "logs"
SHOTS = EVIDENCE / "screenshots"


def utc_now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime()) + f".{int(time.time() * 1000) % 1000:03d}Z"


def wait_window(timeout_s: float = 90.0, title: str = "Maestro Desktop Client"):
    """Wait for the real Tauri window and return it once it is off-screen-free."""
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        win = auto.WindowControl(searchDepth=2, Name=title)
        if win.Exists(2, 0.3):
            return win
        time.sleep(0.25)
    return None


def all_texts(root, limit: int = 4000) -> list[str]:
    """Collect Name of every control in the subtree (depth-first)."""
    out: list[str] = []
    stack = [root]
    while stack and len(out) < limit:
        ctrl = stack.pop()
        try:
            name = ctrl.Name
            if name:
                out.append(name)
        except Exception:
            pass
        try:
            stack.extend(ctrl.GetChildren())
        except Exception:
            pass
    return out


def find_by_name(root, name: str, control_type: str | None = None, exact: bool = True,
                 timeout_s: float = 2.0):
    """Find a descendant control by name, polling until timeout."""
    deadline = time.time() + timeout_s
    while True:
        stack = [root]
        while stack:
            ctrl = stack.pop()
            try:
                cname = ctrl.Name
                ctype = ctrl.ControlTypeName
                hit_name = (cname == name) if exact else (name in cname)
                hit_type = control_type is None or ctype == control_type
                if hit_name and hit_type:
                    return ctrl
            except Exception:
                pass
            try:
                stack.extend(ctrl.GetChildren())
            except Exception:
                pass
        if time.time() >= deadline:
            return None
        time.sleep(0.05)


def text_present(root, needle: str) -> bool:
    for name in all_texts(root):
        if needle in name:
            return True
    return False


def wait_text(root, needle: str, timeout_s: float = 3.0) -> tuple[bool, float]:
    """Poll for a text fragment; returns (found, elapsed_ms)."""
    started = time.perf_counter()
    while (time.perf_counter() - started) < timeout_s:
        if text_present(root, needle):
            return True, round((time.perf_counter() - started) * 1000, 1)
        time.sleep(0.02)
    return False, round((time.perf_counter() - started) * 1000, 1)


def text_visible_duration(root, needle: str, timeout_s: float = 5.0) -> tuple[bool, float]:
    """Return whether `needle` appeared and for how long it stayed visible (ms)."""
    started = time.perf_counter()
    first_seen = None
    last_seen = None
    while (time.perf_counter() - started) < timeout_s:
        if text_present(root, needle):
            now = time.perf_counter()
            if first_seen is None:
                first_seen = now
            last_seen = now
        else:
            if first_seen is not None:
                break
        time.sleep(0.025)
    if first_seen is None:
        return False, 0.0
    end = last_seen if last_seen is not None else first_seen
    return True, round((end - first_seen) * 1000 + 25, 1)


def shot(control, filename: str) -> dict:
    """GDI screenshot through the approved uiautomation Bitmap channel."""
    SHOTS.mkdir(parents=True, exist_ok=True)
    path = SHOTS / filename
    info = {"file": filename, "utc": utc_now(), "ok": False, "bytes": 0}
    try:
        auto.SetForegroundWindow(control)
    except Exception:
        pass
    time.sleep(0.2)
    try:
        bmp = auto.Bitmap.FromControl(control)
        bmp.ToFile(str(path))
        info["ok"] = path.exists() and path.stat().st_size > 0
        info["bytes"] = path.stat().st_size if path.exists() else 0
    except Exception as exc:  # report honestly, never fake
        info["error"] = repr(exc)
    return info


def dump_tree(root, dest: Path, max_depth: int = 30) -> None:
    lines: list[str] = []

    def walk(ctrl, depth: int):
        if depth > max_depth:
            return
        try:
            lines.append(f"{'  ' * depth}{ctrl.ControlTypeName} name={ctrl.Name!r} "
                         f"class={ctrl.ClassName!r} offscreen={ctrl.IsOffscreen}")
        except Exception:
            return
        try:
            for child in ctrl.GetChildren():
                walk(child, depth + 1)
        except Exception:
            pass

    walk(root, 0)
    dest.write_text("\n".join(lines) + "\n", encoding="utf-8")


def append_jsonl(path: Path, record: dict) -> None:
    with path.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(record, ensure_ascii=False) + "\n")
