#!/usr/bin/env python3
"""Launch the exact-head release client as a real macOS GUI process.

Stdout/stderr are captured to evidence logs; the process is kept in the
foreground of this supervising script so task management retains control.
"""
import datetime
import pathlib
import subprocess
import sys
import time

EVID = pathlib.Path(__file__).resolve().parent.parent
BIN = EVID.parents[4] / "src-tauri/desktop/target/release/maestro-desktop"
OUT = EVID / "logs/client-stdout.raw.log"
ERR = EVID / "logs/client-stderr.raw.log"
PIDFILE = EVID / "logs/client-pid.txt"


def utc():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


with OUT.open("wb") as out, ERR.open("wb") as err:
    p = subprocess.Popen([str(BIN)], stdout=out, stderr=err, cwd=str(EVID))
    PIDFILE.write_text(str(p.pid) + "\n")
    with (EVID / "logs/actions.log").open("a") as f:
        f.write("%s LAUNCH pid=%s bin=%s\n" % (utc(), p.pid, BIN))
    print("launched pid=%s at=%s" % (p.pid, utc()), flush=True)
    code = p.wait()
    with (EVID / "logs/actions.log").open("a") as f:
        f.write("%s EXIT pid=%s code=%s\n" % (utc(), p.pid, code))
    print("exited pid=%s code=%s" % (p.pid, code), flush=True)
    sys.exit(code)
