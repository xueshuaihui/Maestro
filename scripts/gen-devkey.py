#!/usr/bin/env python3
"""Generate the local development signing keypair (UPD-001 §13).

    python3 scripts/gen-devkey.py --out .devkeys --key-id dev-2026

The secret half is written with mode 0600 and is gitignored; only the
`.pub.json` is meant to be pinned into the shell. Refuses to overwrite an
existing key unless `--force`, because a silent key rotation invalidates every
pack built earlier and looks like a signature bug.
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from update_pack import keys  # noqa: E402

if __name__ == "__main__":
    try:
        raise SystemExit(keys.main(sys.argv[1:]))
    except keys.KeyError_ as exc:
        print(f"gen-devkey: {exc}", file=sys.stderr)
        raise SystemExit(1)
