"""Kill the daemon shown in the real UI and sample UI state without any clicks.

Usage: python kill_monitor.py <output.jsonl> [duration_seconds=6]
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from health_snapshot import snapshot  # noqa: E402


def brief(data, elapsed_ms=None):
    f = data["fields"]
    return {
        "elapsed_ms_from_kill": elapsed_ms,
        "captured_at_utc": data["captured_at_utc"],
        "state": f.get("State"),
        "reason": f.get("Reason"),
        "instance_id": f.get("Instance ID"),
        "pid": f.get("PID"),
        "heartbeat_seq": f.get("Heartbeat Seq"),
        "heartbeat_at": f.get("Heartbeat At"),
        "correlation_id": f.get("Correlation ID"),
        "health_banner": data["health_banner"],
        "uia_text_item_count": data["uia_text_item_count"],
        "has_ready_text": any(n.strip() == "Ready" for n in data["named_text_nodes"]),
    }


def main():
    out = sys.argv[1]
    duration = float(sys.argv[2]) if len(sys.argv) > 2 else 6.0
    pre = snapshot()
    pid = (pre["fields"].get("PID") or "").strip()
    if not pid.isdigit():
        raise SystemExit("UI PID is not numeric: " + repr(pid))
    records = []
    with open(out, "w", encoding="utf-8") as fh:
        def write(rec):
            records.append(rec)
            fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
            fh.flush()

        write({"event": "pre_kill", **brief(pre)})
        cmd = ["taskkill", "/PID", pid, "/F"]
        t0 = time.monotonic()
        kill_started_utc = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=30)
        tkill = time.monotonic()
        write({
            "event": "taskkill",
            "command": " ".join(cmd),
            "started_at_utc": kill_started_utc,
            "finished_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "returncode": r.returncode,
            "stdout": r.stdout,
            "stderr": r.stderr,
            "duration_ms": int((tkill - t0) * 1000),
        })
        deadline = tkill + duration
        while time.monotonic() <= deadline:
            try:
                data = snapshot()
                write({"event": "sample", **brief(
                    data, int((time.monotonic() - tkill) * 1000))})
            except SystemExit as exc:
                write({"event": "sample_error",
                       "elapsed_ms_from_kill": int((time.monotonic() - tkill) * 1000),
                       "error": str(exc)})
            time.sleep(0.12)
    samples = [r for r in records if r["event"] == "sample"]
    flips = [r for r in samples if r["state"] == "DISCONNECTED"
             and r["reason"] in ("connect_refused", "heartbeat_stale", "probe_timeout")]
    print(json.dumps({
        "out": out,
        "killed_pid": pid,
        "sample_count": len(samples),
        "first_disconnected_ms": flips[0]["elapsed_ms_from_kill"] if flips else None,
        "states_after_first_flip": sorted({r["state"] for r in samples[
            samples.index(flips[0]) + 1:]}) if flips else None,
    }, ensure_ascii=False))


if __name__ == "__main__":
    main()
