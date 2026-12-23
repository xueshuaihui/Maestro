#!/usr/bin/env python3
"""Verify a Maestro update chain, or run the whole negative matrix.

    python3 scripts/verify-update-pack.py --selftest

    python3 scripts/verify-update-pack.py \
        --index-url http://127.0.0.1:8787/stable/macos/aarch64/index-macos-aarch64.json \
        --pubkey .devkeys/dev-2026.pub.json \
        --shell-version 0.0.1

Exit code 0 means the chain is publishable: signature, monotonic seq, contract,
min_shell, db range, pack hash, tar contents and per-file hashes all agree.
Any rejection prints `REJECTED <code>: <reason>` with the same code the shell
surfaces to the user (UPD-001 §6.2).
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from update_pack import verify  # noqa: E402

if __name__ == "__main__":
    raise SystemExit(verify.main())
