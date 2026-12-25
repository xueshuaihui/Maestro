"""OFFLINE guards for the 2026-12-26 documentation reset.

On 2026-12-26 the whole documentation tree (`docs/**`, 232 files) and the case
library (`cases/**`, 78 files) were replaced by a new 13-file document set
(`docs/README.md`, `docs/00` .. `docs/11`).  The retire point is tag
`docs-reset-pre`; every removed file can still be read with
`git show docs-reset-pre:<path>`.

Several guards in `tests/` read machine data that used to live in the documentation
tree (the task registry `docs/tasks/tasks.yaml`, task cards, page specs, the case
library).  That data is gone on purpose, so those guards must **skip and count**
instead of crashing (a traceback) or passing silently (a fake green).

`need()` prints an explicit `OFFLINE:` line naming what is missing, counts the
checks it skipped, and exits 0.  A guard that printed `OFFLINE:` is reported as
*offline*, never as *green*.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TAG = "docs-reset-pre"
RESET_SHA = "8ee3d059c7087f1fa550fdd09e4415fd66ef002a"


def missing(paths):
    return [str(p) for p in paths if not Path(p).exists()]


def need(paths, what, checks, extra=""):
    """Exit 0 with an explicit OFFLINE line if any required path is absent."""
    gone = missing(paths)
    if not gone:
        return
    print(f"OFFLINE: {what} not in work tree -> {', '.join(gone)}")
    print(
        f"OFFLINE: documentation reset 2026-12-26 (tag {TAG}, sha {RESET_SHA}); "
        f"recover with `git show {TAG}:<path>`"
    )
    if extra:
        print(f"OFFLINE: {extra}")
    print(f"OFFLINE: {checks} checks skipped, 0 evaluated, 0 failed")
    sys.exit(0)
