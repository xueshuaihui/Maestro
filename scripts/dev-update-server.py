#!/usr/bin/env python3
"""Serve a built update tree on loopback for development (UPD-001 §10.6).

    python3 scripts/dev-update-server.py --root dist/update --port 8787

Then point the app at it:

    update.index_url = "http://127.0.0.1:8787/stable/macos/aarch64/index-macos-aarch64.json"

This server binds 127.0.0.1 only and is never used in production; production
reads the same files from GitHub Releases. Fault injection for testing the
updater's unhappy paths:

    ?fail=500 | ?fail=404
    ?fail=truncate&at=<bytes>
    ?fail=corrupt&at=<byte offset>
    ?slow&bps=<bytes per second>
    ?fail=delay&ms=<milliseconds>
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from update_pack import server  # noqa: E402

if __name__ == "__main__":
    raise SystemExit(server.main())
