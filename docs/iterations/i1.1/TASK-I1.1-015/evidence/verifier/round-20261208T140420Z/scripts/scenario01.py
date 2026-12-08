"""Scenario CLIENT-TASK-I1.1-015-01: health block shows real IPC state (AC-01).

Drives the REAL client with real mouse input, reads the Daemon Health block over
UIA between clicks, and captures the client log window for each step so the
UI-visible Correlation ID can be matched against a log line verbatim.

Usage: python scenario01.py <round_dir>
"""

import json
import os
import sys
import time

import uiautomation as auto

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import health_read  # noqa: E402
import shotpy  # noqa: E402
import winctrl  # noqa: E402

REFRESH = "Refresh Health"


def utc():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def epoch_ms():
    return int(time.time() * 1000)


def proc_info(pid):
    """Real process facts for a pid: existence, parent pid, command line."""
    ps = (
        f"Get-CimInstance Win32_Process -Filter 'ProcessId={pid}' | "
        "Select-Object ProcessId,ParentProcessId,Name,CommandLine,CreationDate | "
        "ConvertTo-Json -Compress -Depth 3"
    )
    r = __import__("subprocess").run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command", ps],
        capture_output=True, text=True, timeout=90,
    )
    text = (r.stdout or "").strip()
    if r.returncode != 0 or not text:
        return {"exists": False, "stderr": (r.stderr or "")[:300]}
    data = json.loads(text)
    if isinstance(data, list):
        data = data[0] if data else {}
    return {
        "exists": bool(data),
        "pid": data.get("ProcessId"),
        "parent_pid": data.get("ParentProcessId"),
        "name": data.get("Name"),
        "command_line": data.get("CommandLine"),
        "created": data.get("CreationDate"),
    }


def log_tail(path, offset):
    with open(path, "rb") as fh:
        fh.seek(offset)
        chunk = fh.read()
    end = os.path.getsize(path)
    lines = [ln for ln in chunk.decode("utf-8", "replace").splitlines() if ln.strip()]
    return end, lines


def click_button(name, wait=0.7):
    """Click a Daemon Health button with real hardware input, re-reading the
    UIA rects until Chromium finishes rebuilding its tree after activation."""
    import ctypes

    h = health_read.hwnd()
    ctypes.windll.user32.SetForegroundWindow(h)
    time.sleep(0.4)

    last = {}
    rects = {}
    for _ in range(8):
        last = health_read.read()
        rects = last.get("buttons") or {}
        if name in rects:
            break
        time.sleep(0.35)
    if name not in rects:
        raise SystemExit(
            f"button not found: {name} (ok={last.get('ok')} err={last.get('error')} "
            f"got={list(rects)})")

    rect = rects[name]
    x = (rect[0] + rect[2]) // 2
    y = (rect[1] + rect[3]) // 2
    auto.Click(x, y, waitTime=0.05)
    time.sleep(wait)
    return {"button": name, "point": [x, y], "rect": rect, "clicked_at_utc": utc(),
            "clicked_at_ms": epoch_ms()}


def shot(round_dir, name):
    win = winctrl.get_window()
    r = win.BoundingRectangle
    raw, w, h = shotpy.capture(r.left, r.top, r.right - r.left, r.bottom - r.top)
    path = os.path.join(round_dir, "screenshots", name)
    shotpy.write_png(path, raw, w, h)
    return {"path": name, "width": w, "height": h}


def main():
    round_dir = sys.argv[1] if len(sys.argv) > 1 else "."
    log_path = os.path.join(round_dir, "logs", "client-stdout.log")
    out_path = os.path.join(round_dir, "scenarios", "S01-health-state.json")
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    os.makedirs(os.path.join(round_dir, "screenshots"), exist_ok=True)

    win = winctrl.get_window()
    import ctypes

    ctypes.windll.user32.SetForegroundWindow(win.NativeWindowHandle)
    time.sleep(1.2)

    offset = os.path.getsize(log_path) if os.path.exists(log_path) else 0
    report = {
        "scenario_id": "CLIENT-TASK-I1.1-015-01",
        "acceptance_ref": "AC-01",
        "started_at_utc": utc(),
        "started_at_ms": epoch_ms(),
        "client_log": log_path,
        "client_log_offset_start": offset,
        "window": {
            "hwnd": win.NativeWindowHandle,
            "title": win.Name,
            "rect": [win.BoundingRectangle.left, win.BoundingRectangle.top,
                     win.BoundingRectangle.right, win.BoundingRectangle.bottom],
        },
        "steps": [],
    }

    h = health_read.read()
    report["steps"].append({"step": "baseline", "at_utc": utc(), "at_ms": epoch_ms(),
                            "health": h, "screenshot": shot(round_dir, "S01-01-baseline.png")})

    for idx in (1, 2):
        meta = click_button(REFRESH)
        h = health_read.read()
        report["steps"].append({"step": f"refresh-{idx}", "action": meta,
                                "at_utc": utc(), "at_ms": epoch_ms(), "health": h,
                                "screenshot": shot(round_dir, f"S01-0{idx + 1}-refresh-{idx}.png")})
        time.sleep(2.6)

    offset, lines = log_tail(log_path, offset)
    report["client_log_offset_end"] = offset
    report["client_log_lines_after_start"] = lines

    baseline = report["steps"][0]["health"]["fields"]
    s1 = report["steps"][1]["health"]["fields"]
    s2 = report["steps"][2]["health"]["fields"]
    seqs = [int(baseline["Heartbeat Seq"]), int(s1["Heartbeat Seq"]), int(s2["Heartbeat Seq"])]
    cids = [baseline["Correlation ID"], s1["Correlation ID"], s2["Correlation ID"]]
    last_cid = s2["Correlation ID"]

    daemon_pid = int(s2["PID"])
    client_pid = int(s2["Parent PID"])
    proc = proc_info(daemon_pid)
    report["daemon_process"] = proc

    matching_lines = [ln for ln in lines if last_cid in ln]
    report["client_log_lines_for_last_cid"] = matching_lines

    report["assertions"] = {
        "state_running_all_steps": all(
            step["health"]["state"] == "RUNNING" for step in report["steps"]),
        "reason_ok_all_steps": all(step["health"]["reason"] == "ok" for step in report["steps"]),
        "instance_id_stable": len({baseline["Instance ID"], s1["Instance ID"],
                                   s2["Instance ID"]}) == 1,
        "heartbeat_seq": seqs,
        "heartbeat_seq_strictly_increasing": seqs[0] < seqs[1] < seqs[2],
        "correlation_ids": cids,
        "last_correlation_id": last_cid,
        "last_cid_has_desktop_log_line": any(
            last_cid in ln and "[maestro-desktop]" in ln and "command=system.getStatus" in ln
            for ln in lines),
        "last_cid_has_daemon_log_line": any(
            last_cid in ln and "[maestro-daemon]" in ln and "outcome=ok" in ln for ln in lines),
        "daemon_process_exists": proc.get("exists"),
        "daemon_command_line_has_daemon_flag": "--daemon" in (proc.get("command_line") or ""),
        "daemon_parent_pid_matches_ui": proc.get("parent_pid") == client_pid,
        "ui_pid_matches_process": proc.get("pid") == daemon_pid,
    }

    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(report, fh, ensure_ascii=False, indent=1)
    print(json.dumps({"out": out_path, "assertions": report["assertions"]},
                     ensure_ascii=False))
    return 0


def report_tail(path, limit=80):
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        return [ln.rstrip() for ln in fh.readlines()[-limit:]]


if __name__ == "__main__":
    sys.exit(main())
