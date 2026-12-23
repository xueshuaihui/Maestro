#!/usr/bin/env python3
"""Ed25519 key handling for update packs (dev + release).

Formats (both JSON, because a 32-byte seed is not something a human should ever
paste or read, and JSON makes `key_id` travel with the material):

    secret key:  {"schema": "maestro.devkey/1",  "key_id": "...", "alg": "ed25519",
                  "secret_key": "<base64 32-byte seed>", "public_key": "<base64>"}
    public key:  {"schema": "maestro.pubkey/1",  "key_id": "...", "alg": "ed25519",
                  "public_key": "<base64>"}

    signature:   {"schema": "maestro.signature/1", "key_id": "...", "alg": "ed25519",
                  "sig": "<base64 64-byte signature>"}

The signature is detached and covers the exact bytes of the sibling file. This
is why no canonicalisation is needed (UPD-001 §5.3): we never sign a JSON
*document with a field removed*, we sign the file as published.

Secret files are written with mode 0600 and refuse to overwrite an existing key
unless `--force` is given — a silently rotated dev key invalidates every pack
built before it, which is exactly the kind of confusing failure this tool is
supposed to prevent.
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import stat
import sys
from pathlib import Path

from . import ed25519

SECRET_SCHEMA = "maestro.devkey/1"
PUBLIC_SCHEMA = "maestro.pubkey/1"
SIGNATURE_SCHEMA = "maestro.signature/1"


class KeyError_(Exception):
    """Raised when key material is missing, malformed or of the wrong type."""


def _b64(data: bytes) -> str:
    return base64.b64encode(data).decode("ascii")


def _unb64(text: str, what: str) -> bytes:
    try:
        return base64.b64decode(text.encode("ascii"), validate=True)
    except Exception as exc:  # noqa: BLE001 - surfaced with context
        raise KeyError_(f"{what}: not valid base64 ({exc})") from exc


def generate(out_dir: Path, key_id: str, force: bool = False) -> tuple[Path, Path]:
    """Create a secret/public keypair under `out_dir`, returning their paths."""
    out_dir.mkdir(parents=True, exist_ok=True)
    secret_path = out_dir / f"{key_id}.key.json"
    public_path = out_dir / f"{key_id}.pub.json"
    if not force and (secret_path.exists() or public_path.exists()):
        raise KeyError_(
            f"{secret_path} already exists; refusing to rotate silently "
            f"(pass --force if you really mean it)"
        )
    seed = os.urandom(32)
    public = ed25519.public_key(seed)
    secret_doc = {
        "schema": SECRET_SCHEMA,
        "key_id": key_id,
        "alg": "ed25519",
        "secret_key": _b64(seed),
        "public_key": _b64(public),
    }
    public_doc = {
        "schema": PUBLIC_SCHEMA,
        "key_id": key_id,
        "alg": "ed25519",
        "public_key": _b64(public),
    }
    secret_path.write_text(json.dumps(secret_doc, indent=2) + "\n", encoding="utf-8")
    os.chmod(secret_path, stat.S_IRUSR | stat.S_IWUSR)
    public_path.write_text(json.dumps(public_doc, indent=2) + "\n", encoding="utf-8")
    return secret_path, public_path


def load_secret(path: Path) -> dict:
    doc = json.loads(Path(path).read_text(encoding="utf-8"))
    if doc.get("schema") != SECRET_SCHEMA:
        raise KeyError_(f"{path}: schema is {doc.get('schema')!r}, expected {SECRET_SCHEMA!r}")
    if doc.get("alg") != "ed25519":
        raise KeyError_(f"{path}: alg is {doc.get('alg')!r}, only ed25519 is supported")
    seed = _unb64(doc.get("secret_key", ""), f"{path}: secret_key")
    if len(seed) != 32:
        raise KeyError_(f"{path}: secret_key must decode to 32 bytes, got {len(seed)}")
    public = _unb64(doc["public_key"], f"{path}: public_key")
    if len(public) != 32:
        raise KeyError_(f"{path}: public_key must decode to 32 bytes")
    if ed25519.public_key(seed) != public:
        raise KeyError_(f"{path}: public_key does not match secret_key")
    return {
        "schema": SECRET_SCHEMA,
        "key_id": doc["key_id"],
        "seed": seed,
        "public_key": public,
    }


def load_public(path: Path) -> dict:
    doc = json.loads(Path(path).read_text(encoding="utf-8"))
    if doc.get("schema") == SECRET_SCHEMA:
        raise KeyError_(
            f"{path}: this is a secret key file; pin the .pub.json instead"
        )
    if doc.get("schema") != PUBLIC_SCHEMA:
        raise KeyError_(f"{path}: schema is {doc.get('schema')!r}, expected {PUBLIC_SCHEMA!r}")
    if doc.get("alg") != "ed25519":
        raise KeyError_(f"{path}: alg is {doc.get('alg')!r}, only ed25519 is supported")
    public = _unb64(doc.get("public_key", ""), f"{path}: public_key")
    if len(public) != 32:
        raise KeyError_(f"{path}: public_key must decode to 32 bytes")
    return {"schema": PUBLIC_SCHEMA, "key_id": doc["key_id"], "public_key": public}


def sign_bytes(secret: dict, payload: bytes) -> bytes:
    return ed25519.sign(payload, secret["seed"], secret["public_key"])


def verify_bytes(public: dict, payload: bytes, signature: bytes) -> bool:
    return ed25519.verify(signature, payload, public["public_key"])


def signature_document(key_id: str, signature: bytes) -> dict:
    return {
        "schema": SIGNATURE_SCHEMA,
        "key_id": key_id,
        "alg": "ed25519",
        "sig": _b64(signature),
    }


def write_signature(path: Path, key_id: str, signature: bytes) -> None:
    Path(path).write_text(
        json.dumps(signature_document(key_id, signature), indent=2) + "\n",
        encoding="utf-8",
    )


def read_signature(path: Path) -> tuple[str, bytes]:
    try:
        payload = Path(path).read_bytes()
    except FileNotFoundError as exc:
        raise KeyError_(f"{path}: signature file is missing") from exc
    return read_signature_bytes(payload, str(path))


def read_signature_bytes(payload: bytes, label: str = "signature") -> tuple[str, bytes]:
    try:
        doc = json.loads(payload.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise KeyError_(f"{label}: not valid JSON ({exc})") from exc
    if doc.get("schema") != SIGNATURE_SCHEMA:
        raise KeyError_(f"{label}: schema is {doc.get('schema')!r}, expected {SIGNATURE_SCHEMA!r}")
    if doc.get("alg") != "ed25519":
        raise KeyError_(f"{label}: alg is {doc.get('alg')!r}, only ed25519 is supported")
    sig = _unb64(doc.get("sig", ""), f"{label}: sig")
    if len(sig) != 64:
        raise KeyError_(f"{label}: sig must decode to 64 bytes, got {len(sig)}")
    key_id = doc.get("key_id")
    if not isinstance(key_id, str) or not key_id:
        raise KeyError_(f"{label}: key_id is missing")
    return key_id, sig


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="python3 -m update_pack.keys",
        description="Generate or inspect Maestro update signing keys.",
    )
    sub = parser.add_subparsers(dest="cmd", required=True)

    gen = sub.add_parser("gen", help="generate a new Ed25519 keypair")
    gen.add_argument("--out", default=".devkeys", help="output directory (default: .devkeys)")
    gen.add_argument("--key-id", default="dev-2026", help="key identifier recorded in signatures")
    gen.add_argument("--force", action="store_true", help="overwrite an existing keypair")

    args = parser.parse_args(argv)
    if args.cmd == "gen":
        secret_path, public_path = generate(Path(args.out), args.key_id, args.force)
        print(f"secret: {secret_path} (mode 0600, do not commit)")
        print(f"public: {public_path} (safe to commit)")
        return 0
    return 2


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except KeyError_ as exc:
        print(f"keys: {exc}", file=sys.stderr)
        raise SystemExit(1)
