#!/usr/bin/env python3
"""Independent wire-format check against the shared IPC contract.

This script is deliberately written in Python and talks to the running Spike daemon over
the real socket, so a Rust-side bug in envelope construction cannot hide itself. Every
frame is validated against `contracts/ipc.schema.json` 1.4.0 (read-only; the Spike never
modifies the shared contract).

Usage:
    python3 tools/validate_wire_contract.py --runtime /path/to/runtime-dir

Exit code 0 when every checked frame validates, 1 otherwise.
"""

from __future__ import annotations

import argparse
import json
import socket
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

SPIKE_DIR = Path(__file__).resolve().parents[1]
DOCS_ROOT = SPIKE_DIR.parents[2]
CONTRACT_PATH = DOCS_ROOT / "contracts" / "ipc.schema.json"


def load_contract() -> dict:
    return json.loads(CONTRACT_PATH.read_text(encoding="utf-8"))


def validator_for(schema: dict, definition: str) -> Draft202012Validator:
    return Draft202012Validator(
        {"$ref": f"#/$defs/{definition}", "$defs": schema["$defs"]}
    )


class Connection:
    def __init__(self, endpoint: str):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(5.0)
        self.sock.connect(endpoint)
        self.file = self.sock.makefile("rwb", buffering=0)

    def send(self, payload: dict) -> None:
        self.file.write((json.dumps(payload) + "\n").encode("utf-8"))

    def receive(self) -> dict:
        line = self.file.readline()
        if not line:
            raise RuntimeError("connection closed before a frame arrived")
        return json.loads(line.decode("utf-8"))

    def close(self) -> None:
        try:
            self.file.close()
        finally:
            self.sock.close()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runtime", required=True)
    args = parser.parse_args()

    runtime = Path(args.runtime)
    handshake = json.loads((runtime / "handshake.json").read_text(encoding="utf-8"))
    schema = load_contract()

    checks: list[dict] = []

    def check(label: str, definition: str, payload: dict) -> None:
        errors = sorted(validator_for(schema, definition).iter_errors(payload), key=str)
        checks.append(
            {
                "frame": label,
                "schema": f"#/$defs/{definition}",
                "valid": not errors,
                "errors": [f"{list(e.path)}: {e.message}" for e in errors],
            }
        )

    conn = Connection(handshake["endpoint"])
    try:
        request = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "session.authenticate",
            "params": {"token": handshake["token"]},
            "contract_version": "1.4.0",
        }
        check("command:session.authenticate", "CommandEnvelope", request)
        conn.send(request)
        auth = conn.receive()
        check("response:session.authenticate", "SuccessResponse", auth)

        for name, params in (
            ("system.getVersion", {}),
            ("system.getStatus", {}),
            ("event.replay", {"after_cursor": 0, "limit": 5}),
        ):
            conn.send(
                {"jsonrpc": "2.0", "id": 2, "method": name, "params": params}
            )
            response = conn.receive()
            check(f"response:{name}", "SuccessResponse", response)
            if name == "system.getVersion":
                check("result:system.getVersion", "VersionInfo", response["result"])
            elif name == "system.getStatus":
                check("result:system.getStatus", "SystemStatus", response["result"])
            else:
                check("result:event.replay", "EventPage", response["result"])

        conn.send(
            {"jsonrpc": "2.0", "id": 3, "method": "event.subscribe", "params": {"after_cursor": 0}}
        )
        subscription = conn.receive()
        check("response:event.subscribe", "SuccessResponse", subscription)
        check("result:event.subscribe", "Subscription", subscription["result"])

        # The daemon emits one startup event, so at least one notification must follow.
        notification = conn.receive()
        check("notification:event", "EventEnvelope", notification["params"])
    finally:
        conn.close()

    # Rejection frame on a fresh connection with a wrong token.
    bad = Connection(handshake["endpoint"])
    try:
        bad.send(
            {
                "jsonrpc": "2.0",
                "id": 9,
                "method": "session.authenticate",
                "params": {"token": "0" * 64},
            }
        )
        rejection = bad.receive()
        check("error:unauthenticated", "ErrorResponse", rejection)
    finally:
        bad.close()

    failures = [c for c in checks if not c["valid"]]
    print(
        json.dumps(
            {
                "contract_path": str(CONTRACT_PATH.relative_to(DOCS_ROOT)),
                "contract_version": "1.4.0",
                "frames_checked": len(checks),
                "failures": len(failures),
                "checks": checks,
            },
            indent=2,
        )
    )
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
