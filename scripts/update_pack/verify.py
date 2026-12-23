#!/usr/bin/env python3
"""Client-side verification of a Maestro runtime pack (reference implementation).

This is the executable form of UPD-001 §5.3 + §8: it walks the same chain the
Rust shell must walk, and it fails with the same error codes the product shows:

    index.json        signature (Ed25519, pinned key)   -> UPD_SIG_INVALID
    index.seq         monotonic vs what we have seen    -> UPD_ROLLED_BACK_VERSION
    release entry     contract / min_shell / db range   -> UPD_INCOMPATIBLE_*
    manifest.json     signature                         -> UPD_SIG_INVALID
    manifest.files    paths, modes, budgets             -> UPD_PATH_ESCAPE / UPD_PACK_EXEC
    pack bytes        size + sha256                     -> UPD_SIZE / UPD_HASH_MISMATCH
    tar entries       only declared regular files       -> UPD_MANIFEST_SCHEMA
    per-file bytes    sha256 + size + mode              -> UPD_HASH_MISMATCH

`--selftest` builds a real pack, serves it from the loopback dev source and runs
the negative matrix (tampered index/manifest/pack, wrong key, replay, contract
drift, path escape, smuggled executable, HTTP faults, truncated body). It also
cross-checks the pure-Python Ed25519 against Node's OpenSSL-backed `crypto`, so
a bug in the hand-rolled signer cannot pass unnoticed.

The point of this file is not "a second implementation for fun". It is the only
way to prove *before* the Rust verifier exists that the artifacts, the signature
scope and the failure taxonomy actually work end to end.
"""
from __future__ import annotations

import argparse
import base64
import gzip
import hashlib
import http.client
import io
import json
import os
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import threading
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import urlparse

from . import keys, pack, server, version

INDEX_SCHEMA = pack.INDEX_SCHEMA
MANIFEST_SCHEMA = pack.MANIFEST_SCHEMA
MAX_PACK_BYTES = pack.MAX_TOTAL_BYTES + 64 * 1024 * 1024

DEFAULT_ALLOWED_HOSTS = {
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "127.0.0.1",
    "localhost",
    "::1",
}

VALID_MODES = {"0644", "0755"}


class VerifyError(Exception):
    """A rejection with a stable, user-visible code (UPD-001 §6.2)."""

    def __init__(self, code: str, message: str):
        super().__init__(f"{code}: {message}")
        self.code = code
        self.message = message


# --------------------------------------------------------------------------- #
# HTTP
# --------------------------------------------------------------------------- #
class _AllowlistRedirect(urllib.request.HTTPRedirectHandler):
    def __init__(self, allowed: set[str]):
        super().__init__()
        self.allowed = allowed

    def redirect_request(self, req, fp, code, msg, headers, newurl):  # noqa: D401
        host = urlparse(newurl).hostname or ""
        if host not in self.allowed:
            raise VerifyError(
                "UPD_HTTP",
                f"refusing redirect to non-allowlisted host {host!r} (SSRF guard)",
            )
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def fetch(url: str, allowed: set[str], timeout: float = 15.0) -> bytes:
    parsed = urlparse(url)
    if parsed.scheme not in ("http", "https"):
        raise VerifyError("UPD_MANIFEST_SCHEMA", f"unsupported URL scheme in {url!r}")
    host = parsed.hostname or ""
    if host not in allowed:
        raise VerifyError("UPD_HTTP", f"host {host!r} is not allowlisted")
    opener = urllib.request.build_opener(_AllowlistRedirect(allowed))
    request = urllib.request.Request(url, headers={"User-Agent": "maestro-update-verifier/1"})
    try:
        with opener.open(request, timeout=timeout) as response:
            return response.read()
    except VerifyError:
        raise
    except urllib.error.HTTPError as exc:
        raise VerifyError("UPD_HTTP", f"HTTP {exc.code} for {url}") from exc
    except http.client.IncompleteRead as exc:
        raise VerifyError("UPD_NET", f"connection truncated after {len(exc.partial)} bytes") from exc
    except (urllib.error.URLError, socket.timeout, ConnectionError, OSError) as exc:
        raise VerifyError("UPD_NET", f"cannot fetch {url}: {exc}") from exc


# --------------------------------------------------------------------------- #
# Structural checks
# --------------------------------------------------------------------------- #
def _load_json(payload: bytes, what: str) -> dict:
    try:
        document = json.loads(payload.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise VerifyError("UPD_MANIFEST_SCHEMA", f"{what} is not valid JSON: {exc}") from exc
    if not isinstance(document, dict):
        raise VerifyError("UPD_MANIFEST_SCHEMA", f"{what} must be a JSON object")
    return document


def _verify_signature(payload: bytes, signature_payload: bytes, public: dict, what: str) -> None:
    try:
        key_id, signature = keys.read_signature_bytes(signature_payload)
    except keys.KeyError_ as exc:
        raise VerifyError("UPD_SIG_INVALID", f"{what}: {exc}") from exc
    if key_id != public["key_id"]:
        raise VerifyError(
            "UPD_SIG_INVALID",
            f"{what}: signed by {key_id!r} but {public['key_id']!r} is pinned",
        )
    if not keys.verify_bytes(public, payload, signature):
        raise VerifyError("UPD_SIG_INVALID", f"{what}: signature does not verify")


def _check_pack_path(path: str) -> None:
    try:
        pack.validate_relative_path(path)
    except pack.PackError as exc:
        raise VerifyError("UPD_PATH_ESCAPE", str(exc)) from exc


def verify_index(index_bytes: bytes, signature_bytes: bytes, public: dict, ctx: dict) -> dict:
    _verify_signature(index_bytes, signature_bytes, public, "index")
    document = _load_json(index_bytes, "index")
    if document.get("schema") != INDEX_SCHEMA:
        raise VerifyError("UPD_MANIFEST_SCHEMA", f"index schema is {document.get('schema')!r}")
    seq = document.get("seq")
    if not isinstance(seq, int) or seq < 1:
        raise VerifyError("UPD_MANIFEST_SCHEMA", "index seq must be a positive integer")
    if ctx.get("seen_seq") is not None and seq < ctx["seen_seq"]:
        raise VerifyError(
            "UPD_ROLLED_BACK_VERSION",
            f"index seq {seq} is older than the last seen {ctx['seen_seq']} (downgrade)",
        )
    releases = document.get("releases")
    if not isinstance(releases, list) or not releases:
        raise VerifyError("UPD_MANIFEST_SCHEMA", "index has no releases")
    matches = [
        entry
        for entry in releases
        if isinstance(entry, dict)
        and entry.get("platform") == ctx["platform"]
        and entry.get("arch") == ctx["arch"]
    ]
    if not matches:
        raise VerifyError(
            "UPD_MANIFEST_SCHEMA",
            f"index has no release for {ctx['platform']}/{ctx['arch']}",
        )
    if len(matches) > 1:
        raise VerifyError("UPD_MANIFEST_SCHEMA", "index is ambiguous: multiple matching releases")
    entry = matches[0]

    for field in ("release_id", "runtime_version", "contract_version", "min_shell_version"):
        if not isinstance(entry.get(field), str) or not entry[field]:
            raise VerifyError("UPD_MANIFEST_SCHEMA", f"release.{field} is missing")
    if entry["contract_version"] != ctx["contract_version"]:
        raise VerifyError(
            "UPD_INCOMPATIBLE_CONTRACT",
            f"pack speaks contract {entry['contract_version']}, shell speaks {ctx['contract_version']}",
        )
    try:
        if not version.at_least(ctx["shell_version"], entry["min_shell_version"]):
            raise VerifyError(
                "UPD_INCOMPATIBLE_SHELL",
                f"pack needs shell >= {entry['min_shell_version']}, running {ctx['shell_version']}",
            )
        if not version.at_least(ctx["shell_version"], document.get("min_shell_version", "0.0.0")):
            raise VerifyError(
                "UPD_INCOMPATIBLE_SHELL",
                f"index needs shell >= {document.get('min_shell_version')}, running {ctx['shell_version']}",
            )
    except version.VersionError as exc:
        raise VerifyError("UPD_MANIFEST_SCHEMA", str(exc)) from exc

    db = entry.get("db_schema")
    if not isinstance(db, dict) or not all(isinstance(db.get(k), str) for k in ("min", "max")):
        raise VerifyError("UPD_MANIFEST_SCHEMA", "release.db_schema.{min,max} are required")
    try:
        if not (version.at_least(ctx["db_schema"], db["min"]) and version.at_least(db["max"], ctx["db_schema"])):
            raise VerifyError(
                "UPD_DB_SCHEMA",
                f"db schema {ctx['db_schema']} outside pack range {db['min']}..{db['max']}",
            )
    except version.VersionError as exc:
        raise VerifyError("UPD_MANIFEST_SCHEMA", str(exc)) from exc

    if entry.get("pack_format") not in ("tar.gz", "tar.zst"):
        raise VerifyError("UPD_MANIFEST_SCHEMA", "release.pack_format must be tar.gz or tar.zst")
    size = entry.get("pack_size")
    if not isinstance(size, int) or size <= 0:
        raise VerifyError("UPD_MANIFEST_SCHEMA", "release.pack_size must be a positive integer")
    if size > MAX_PACK_BYTES:
        raise VerifyError("UPD_SIZE", f"pack declares {size} bytes (limit {MAX_PACK_BYTES})")
    for field in ("manifest_url", "manifest_sig_url", "pack_url"):
        value = entry.get(field)
        if not isinstance(value, str) or not value.startswith(("http://", "https://")):
            raise VerifyError("UPD_MANIFEST_SCHEMA", f"release.{field} must be an absolute URL")
    digest = entry.get("pack_sha256")
    if not isinstance(digest, str) or len(digest) != 64:
        raise VerifyError("UPD_MANIFEST_SCHEMA", "release.pack_sha256 must be a sha256 hex digest")
    return {"index": document, "release": entry}


def verify_manifest(manifest_bytes: bytes, signature_bytes: bytes, public: dict, entry: dict) -> dict:
    _verify_signature(manifest_bytes, signature_bytes, public, "manifest")
    document = _load_json(manifest_bytes, "manifest")
    if document.get("schema") != MANIFEST_SCHEMA:
        raise VerifyError("UPD_MANIFEST_SCHEMA", f"manifest schema is {document.get('schema')!r}")
    for field in ("release_id", "runtime_version", "contract_version", "min_shell_version",
                  "platform", "arch", "pack_format"):
        if document.get(field) != entry.get(field):
            raise VerifyError(
                "UPD_MANIFEST_SCHEMA",
                f"manifest.{field} {document.get(field)!r} disagrees with index {entry.get(field)!r}",
            )
    files = document.get("files")
    if not isinstance(files, list) or not files:
        raise VerifyError("UPD_MANIFEST_SCHEMA", "manifest has no files")
    if len(files) > pack.MAX_FILES:
        raise VerifyError("UPD_SIZE", f"manifest lists {len(files)} files (limit {pack.MAX_FILES})")

    declared: dict[str, dict] = {}
    previous = ""
    total = 0
    for item in files:
        if not isinstance(item, dict):
            raise VerifyError("UPD_MANIFEST_SCHEMA", "manifest.files entries must be objects")
        path = item.get("path")
        if not isinstance(path, str):
            raise VerifyError("UPD_MANIFEST_SCHEMA", "manifest entry without a path")
        _check_pack_path(path)
        if path in declared:
            raise VerifyError("UPD_MANIFEST_SCHEMA", f"duplicate manifest path {path!r}")
        if previous and path < previous:
            raise VerifyError("UPD_MANIFEST_SCHEMA", "manifest.files must be sorted by path")
        previous = path
        size = item.get("size")
        digest = item.get("sha256")
        mode = item.get("mode")
        if not isinstance(size, int) or size < 0:
            raise VerifyError("UPD_MANIFEST_SCHEMA", f"{path}: invalid size")
        if size > pack.MAX_FILE_BYTES:
            raise VerifyError("UPD_SIZE", f"{path}: {size} bytes exceeds per-file limit")
        if not isinstance(digest, str) or len(digest) != 64:
            raise VerifyError("UPD_MANIFEST_SCHEMA", f"{path}: invalid sha256")
        if mode not in VALID_MODES:
            raise VerifyError("UPD_MANIFEST_SCHEMA", f"{path}: mode must be 0644 or 0755")
        total += size
        declared[path] = {"path": path, "size": size, "sha256": digest, "mode": mode}
    if total > pack.MAX_TOTAL_BYTES:
        raise VerifyError("UPD_SIZE", f"manifest payload {total} bytes exceeds the pack limit")

    entrypoints = document.get("entrypoints")
    if not isinstance(entrypoints, dict):
        raise VerifyError("UPD_MANIFEST_SCHEMA", "manifest.entrypoints is missing")
    web_index = entrypoints.get("web_index")
    if web_index not in declared:
        raise VerifyError("UPD_MANIFEST_SCHEMA", "entrypoints.web_index is not in files")
    daemon = entrypoints.get("daemon")
    expected_daemon = "bin/maestro-daemon" if entry["platform"] != "windows" else "bin/maestro-daemon.exe"
    if daemon is not None:
        if daemon != expected_daemon:
            raise VerifyError("UPD_PACK_EXEC", f"daemon must be {expected_daemon}, not {daemon!r}")
        if declared[daemon]["mode"] != "0755":
            raise VerifyError("UPD_PACK_EXEC", f"{daemon} must be mode 0755")
    for path, item in declared.items():
        if item["mode"] == "0755" and path != daemon:
            raise VerifyError("UPD_PACK_EXEC", f"executable not allowlisted: {path}")
    return {"document": document, "files": declared, "daemon": daemon}


def _decompress(payload: bytes, pack_format: str) -> bytes:
    if pack_format == "tar.gz":
        try:
            return gzip.decompress(payload)
        except OSError as exc:
            raise VerifyError("UPD_PACK_FORMAT", f"not a valid gzip stream: {exc}") from exc
    try:
        from compression import zstd
    except ImportError as exc:  # pragma: no cover
        raise VerifyError("UPD_PACK_FORMAT", "this python cannot read tar.zst") from exc
    try:
        return zstd.decompress(payload)
    except Exception as exc:  # noqa: BLE001 - zstd raises its own type
        raise VerifyError("UPD_PACK_FORMAT", f"not a valid zstd stream: {exc}") from exc


def verify_pack(payload: bytes, entry: dict, manifest: dict, dest: Path) -> dict:
    if len(payload) != entry["pack_size"]:
        raise VerifyError(
            "UPD_SIZE",
            f"pack is {len(payload)} bytes, index declares {entry['pack_size']}",
        )
    digest = hashlib.sha256(payload).hexdigest()
    if digest != entry["pack_sha256"]:
        raise VerifyError("UPD_HASH_MISMATCH", f"pack sha256 {digest} != {entry['pack_sha256']}")
    raw = _decompress(payload, entry["pack_format"])
    dest.mkdir(parents=True, exist_ok=True)
    declared = manifest["files"]
    seen: set[str] = set()
    try:
        with tarfile.open(fileobj=io.BytesIO(raw), mode="r:") as archive:
            for member in archive:
                if not member.isfile():
                    raise VerifyError(
                        "UPD_PATH_ESCAPE",
                        f"tar entry {member.name!r} is not a regular file",
                    )
                name = member.name[2:] if member.name.startswith("./") else member.name
                _check_pack_path(name)
                if name not in declared:
                    raise VerifyError("UPD_MANIFEST_SCHEMA", f"undeclared tar entry {name!r}")
                if name in seen:
                    raise VerifyError("UPD_MANIFEST_SCHEMA", f"duplicate tar entry {name!r}")
                item = declared[name]
                if member.size != item["size"]:
                    raise VerifyError(
                        "UPD_HASH_MISMATCH",
                        f"{name}: {member.size} bytes != declared {item['size']}",
                    )
                if (member.mode & 0o7777) != int(item["mode"], 8):
                    raise VerifyError("UPD_PACK_EXEC", f"{name}: mode drift {oct(member.mode)}")
                handle = archive.extractfile(member)
                if handle is None:
                    raise VerifyError("UPD_MANIFEST_SCHEMA", f"{name}: unreadable tar entry")
                data = handle.read()
                if hashlib.sha256(data).hexdigest() != item["sha256"]:
                    raise VerifyError("UPD_HASH_MISMATCH", f"{name}: content hash mismatch")
                target = dest / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
                os.chmod(target, int(item["mode"], 8))
                seen.add(name)
    except tarfile.TarError as exc:
        raise VerifyError("UPD_MANIFEST_SCHEMA", f"pack is not a valid tar: {exc}") from exc
    missing = set(declared) - seen
    if missing:
        raise VerifyError(
            "UPD_MANIFEST_SCHEMA",
            f"manifest lists files the pack does not contain: {sorted(missing)[:3]}",
        )
    return {"files": len(seen), "bytes": len(payload)}


def run_chain(
    index_url: str,
    public: dict,
    ctx: dict,
    workdir: Path,
    allowed: set[str] | None = None,
    faults: dict[str, str] | None = None,
) -> dict:
    """Walk the whole chain.

    `faults` is a test-only hook: it appends a dev-source query string
    (`fail=500`, `fail=truncate&at=64`, `slow&bps=...`) to one specific stage
    so a failure can be injected without lying about the URL layout. Keys are
    `index`, `index_sig`, `manifest`, `manifest_sig`, `pack`.
    """
    allowed = allowed or DEFAULT_ALLOWED_HOSTS
    faults = faults or {}

    def at(stage: str, url: str) -> str:
        fault = faults.get(stage)
        if not fault:
            return url
        return f"{url}{'&' if '?' in url else '?'}{fault}"

    index_bytes = fetch(at("index", index_url), allowed)
    index_result = verify_index(
        index_bytes,
        fetch(at("index_sig", index_url + ".sig"), allowed),
        public,
        ctx,
    )
    entry = index_result["release"]
    manifest_bytes = fetch(at("manifest", entry["manifest_url"]), allowed)
    manifest_result = verify_manifest(
        manifest_bytes,
        fetch(at("manifest_sig", entry["manifest_sig_url"]), allowed),
        public,
        entry,
    )
    pack_bytes = fetch(at("pack", entry["pack_url"]), allowed)
    extract_dir = workdir / entry["release_id"]
    if extract_dir.exists():
        shutil.rmtree(extract_dir)
    pack_result = verify_pack(pack_bytes, entry, manifest_result, extract_dir)
    return {
        "release_id": entry["release_id"],
        "runtime_version": entry["runtime_version"],
        "pack_format": entry["pack_format"],
        "pack_bytes": pack_result["bytes"],
        "files": pack_result["files"],
        "extract_dir": extract_dir,
        "seq": index_result["index"]["seq"],
    }


# --------------------------------------------------------------------------- #
# Self-test
# --------------------------------------------------------------------------- #
def _b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def _unb64url(text: str) -> bytes:
    return base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))


def _interop_with_node(secret: dict) -> list[str]:
    """Cross-check the pure-Python Ed25519 against OpenSSL via Node's crypto."""
    if not shutil.which("node"):
        return ["node not found: interop check skipped"]
    message = b"maestro-update-interop"
    script = r"""
const c = require("crypto");
const mode = process.argv[1];
if (mode === "sign") {
  const { publicKey, privateKey } = c.generateKeyPairSync("ed25519");
  const jwk = publicKey.export({ format: "jwk" });
  const sig = c.sign(null, Buffer.from(process.argv[2], "utf8"), privateKey);
  process.stdout.write(JSON.stringify({ x: jwk.x, sig: sig.toString("base64") }));
} else {
  const key = c.createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x: process.argv[2] },
                                  format: "jwk" });
  const ok = c.verify(null, Buffer.from(process.argv[3], "utf8"), key,
                      Buffer.from(process.argv[4], "base64"));
  process.stdout.write(ok ? "ok" : "bad");
}
"""
    notes = []
    # 1) Node signs, Python verifies.
    out = subprocess.run(
        ["node", "-e", script, "sign", message.decode()],
        capture_output=True, text=True, check=True,
    ).stdout
    payload = json.loads(out)
    node_pub = _unb64url(payload["x"])
    node_sig = base64.b64decode(payload["sig"])
    if not keys.ed25519.verify(node_sig, message, node_pub):
        raise VerifyError("UPD_SIG_INVALID", "python rejected a valid Node signature")
    notes.append("interop: Node sign -> Python verify OK")

    # 2) Python signs, Node verifies.
    ours = keys.ed25519.sign(message, secret["seed"], secret["public_key"])
    out = subprocess.run(
        ["node", "-e", script, "verify", _b64url(secret["public_key"]),
         message.decode(), base64.b64encode(ours).decode()],
        capture_output=True, text=True, check=True,
    ).stdout
    if out != "ok":
        raise VerifyError("UPD_SIG_INVALID", "Node rejected a valid Python signature")
    notes.append("interop: Python sign -> Node verify OK")
    return notes


def _copy_tree(source: Path, dest: Path) -> None:
    shutil.copytree(source, dest)


def _flip_byte(path: Path, offset: int = 10) -> None:
    data = bytearray(path.read_bytes())
    index = min(offset, len(data) - 1)
    data[index] ^= 0xFF
    path.write_bytes(bytes(data))


def _resign(path: Path, secret: dict) -> None:
    keys.write_signature(
        Path(str(path) + ".sig"),
        secret["key_id"],
        keys.sign_bytes(secret, path.read_bytes()),
    )


def _mutate_json(path: Path, mutate) -> None:
    document = json.loads(path.read_text(encoding="utf-8"))
    mutate(document)
    path.write_bytes((json.dumps(document, indent=2, sort_keys=True) + "\n").encode("utf-8"))


def _rebase_index(index_path: Path, old_base: str, new_base: str, secret: dict) -> None:
    """Point a copied index at the copy's own server, then re-sign it."""

    def mutate(document: dict) -> None:
        for release in document["releases"]:
            for field in ("manifest_url", "manifest_sig_url", "pack_url"):
                if release[field].startswith(old_base):
                    release[field] = new_base + release[field][len(old_base):]

    _mutate_json(index_path, mutate)
    _resign(index_path, secret)


def _start_source(root: Path):
    httpd = server.make_server(root, port=0)
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    return httpd, f"http://127.0.0.1:{httpd.server_port}"


def selftest(verbose: bool = True) -> int:
    failures: list[str] = []
    passed = 0

    def check(name: str, fn) -> None:
        nonlocal passed
        try:
            fn()
        except VerifyError as exc:
            failures.append(f"{name}: unexpected {exc.code} ({exc.message})")
            if verbose:
                print(f"FAIL {name}: {exc.code} {exc.message}")
            return
        except Exception as exc:  # noqa: BLE001 - a crash is a failure too
            failures.append(f"{name}: crashed with {type(exc).__name__}: {exc}")
            if verbose:
                print(f"FAIL {name}: crashed: {exc}")
            return
        passed += 1
        if verbose:
            print(f"PASS {name}")

    def expect(name: str, code: str, fn) -> None:
        nonlocal passed
        try:
            fn()
        except VerifyError as exc:
            if exc.code != code:
                failures.append(f"{name}: expected {code}, got {exc.code} ({exc.message})")
                if verbose:
                    print(f"FAIL {name}: expected {code}, got {exc.code}")
                return
            passed += 1
            if verbose:
                print(f"PASS {name} -> {exc.code}")
            return
        except Exception as exc:  # noqa: BLE001
            failures.append(f"{name}: expected {code}, crashed with {type(exc).__name__}: {exc}")
            if verbose:
                print(f"FAIL {name}: crashed instead of {code}: {exc}")
            return
        failures.append(f"{name}: expected {code}, but verification succeeded")
        if verbose:
            print(f"FAIL {name}: expected {code}, got success")

    with tempfile.TemporaryDirectory(prefix="maestro-upd-selftest-") as tmp:
        root = Path(tmp)
        keys_dir = root / "keys"
        secret_path, public_path = keys.generate(keys_dir, "dev-2026")
        secret = keys.load_secret(secret_path)
        public = keys.load_public(public_path)

        web = root / "web"
        (web / "assets").mkdir(parents=True)
        (web / "index.html").write_text("<!doctype html><title>Maestro</title>\n", encoding="utf-8")
        (web / "assets/app.js").write_text("console.log('maestro')\n", encoding="utf-8")
        (web / "assets/app.css").write_text("body{margin:0}\n", encoding="utf-8")

        source_root = root / "source"
        source_root.mkdir()
        httpd, base = _start_source(source_root)

        build_args = argparse.Namespace(
            platform="macos", arch="aarch64", out=str(source_root),
            base_url=f"{base}/releases/{{release_id}}", key=str(secret_path), key_id=None,
            web_dir=str(web), daemon_bin=None, content_dir=None,
            runtime_version="1.4.2", contract_version="1.11.0", min_shell="1.2.0",
            db_min="1.4.0", db_max="1.6.0", db_target="1.4.0",
            release_id="rt-selftest-1", notes_url="", seq=1, channel="stable",
            compress="auto", force=True, git_sha="selftest", repo_root=str(root),
        )
        pack.build(build_args)

        index_url = f"{base}/stable/macos/aarch64/index-macos-aarch64.json"
        ctx = {
            "platform": "macos", "arch": "aarch64",
            "shell_version": "1.2.0", "contract_version": "1.11.0",
            "db_schema": "1.4.0", "seen_seq": None,
        }

        def positive() -> dict:
            return run_chain(index_url, public, ctx, root / "work-positive")

        check("positive: index -> manifest -> pack -> files", positive)
        try:
            result = positive()
            extracted = result["extract_dir"] / "web/index.html"
            assert extracted.is_file(), f"web/index.html not extracted to {extracted}"
            assert (result["extract_dir"] / "web/assets/app.js").is_file(), "assets not extracted"
            if verbose:
                print(f"     release {result['release_id']} ({result['pack_format']}), "
                      f"{result['files']} files, {result['pack_bytes']} bytes")
        except VerifyError as exc:
            failures.append(f"positive result: {exc.code} {exc.message}")

        if verbose:
            print("-- negative matrix --")

        servers: list = []

        def make_case(mutator, name: str):
            case_root = root / f"case-{name}"
            _copy_tree(source_root, case_root)
            server_httpd, case_base = _start_source(case_root)
            servers.append(server_httpd)
            # The copied index still points at the *original* server. Rebase its
            # absolute URLs onto this case's server and re-sign, otherwise the
            # negative case would happily verify the untouched original files.
            _rebase_index(rel_index(case_root), base, case_base, secret)
            mutator(case_root)
            case_index = f"{case_base}/stable/macos/aarch64/index-macos-aarch64.json"
            work = root / f"work-{name}"
            return lambda: run_chain(case_index, public, ctx, work,
                                     allowed={"127.0.0.1", "localhost"})

        def rel_index(case_root: Path) -> Path:
            return case_root / "stable/macos/aarch64/index-macos-aarch64.json"

        def rel_manifest(case_root: Path) -> Path:
            return next((case_root / "releases").glob("*/manifest-*.json"))

        def rel_pack(case_root: Path) -> Path:
            return next((case_root / "releases").glob("*/pack-*"))

        expect(
            "tamper index bytes",
            "UPD_SIG_INVALID",
            make_case(lambda r: _flip_byte(rel_index(r)), "index-tamper"),
        )
        expect(
            "tamper manifest bytes",
            "UPD_SIG_INVALID",
            make_case(lambda r: _flip_byte(rel_manifest(r)), "manifest-tamper"),
        )
        expect(
            "tamper index signature",
            "UPD_SIG_INVALID",
            make_case(lambda r: _flip_byte(Path(str(rel_index(r)) + ".sig")), "sig-tamper"),
        )
        expect(
            "tamper pack bytes",
            "UPD_HASH_MISMATCH",
            make_case(lambda r: _flip_byte(rel_pack(r), 64), "pack-tamper"),
        )

        def foreign_key() -> None:
            _secret_path, other_public_path = keys.generate(root / "keys-other", "dev-2026")
            run_chain(index_url, keys.load_public(other_public_path), ctx, root / "work-foreign")

        expect("index signed by a foreign key", "UPD_SIG_INVALID", foreign_key)

        def impostor_same_key_id() -> None:
            # A re-signed index from a different key that merely *claims* the pinned
            # key_id must still fail: key_id is a label, the public key is the anchor.
            secret_path2, _public_path2 = keys.generate(root / "keys-impostor", "dev-2026")
            impostor = keys.load_secret(secret_path2)
            case_root = root / "case-impostor"
            _copy_tree(source_root, case_root)
            server_httpd, case_base = _start_source(case_root)
            servers.append(server_httpd)
            index_path = rel_index(case_root)
            _mutate_json(index_path, lambda document: document.__setitem__("issued_at", "2030-01-01T00:00:00Z"))
            keys.write_signature(Path(str(index_path) + ".sig"), "dev-2026",
                                 keys.sign_bytes(impostor, index_path.read_bytes()))
            run_chain(f"{case_base}/stable/macos/aarch64/index-macos-aarch64.json",
                      public, ctx, root / "work-impostor",
                      allowed={"127.0.0.1", "localhost"})

        expect("impostor key reusing pinned key_id", "UPD_SIG_INVALID", impostor_same_key_id)

        def replay() -> None:
            run_chain(index_url, public, {**ctx, "seen_seq": 2}, root / "work-replay")

        expect("replayed older index", "UPD_ROLLED_BACK_VERSION", replay)

        def contract_drift() -> None:
            run_chain(index_url, public, {**ctx, "contract_version": "9.9.9"},
                      root / "work-contract")

        expect("contract mismatch", "UPD_INCOMPATIBLE_CONTRACT", contract_drift)

        def shell_too_old() -> None:
            run_chain(index_url, public, {**ctx, "shell_version": "0.0.1"},
                      root / "work-shell")

        expect("shell below min_shell", "UPD_INCOMPATIBLE_SHELL", shell_too_old)

        def db_drift() -> None:
            run_chain(index_url, public, {**ctx, "db_schema": "0.0.1"}, root / "work-db")

        expect("db schema outside range", "UPD_DB_SCHEMA", db_drift)

        def path_escape(case_root: Path) -> None:
            manifest = rel_manifest(case_root)

            def mutate(document: dict) -> None:
                document["files"].insert(
                    0, {"path": "../evil.sh", "size": 0,
                        "sha256": hashlib.sha256(b"").hexdigest(), "mode": "0644"}
                )

            _mutate_json(manifest, mutate)
            _resign(manifest, secret)

        expect("path traversal in manifest", "UPD_PATH_ESCAPE",
               make_case(path_escape, "path-escape"))

        def smuggled_exec(case_root: Path) -> None:
            manifest = rel_manifest(case_root)

            def mutate(document: dict) -> None:
                document["files"].insert(
                    0, {"path": "bin/evil", "size": 0,
                        "sha256": hashlib.sha256(b"").hexdigest(), "mode": "0755"}
                )

            _mutate_json(manifest, mutate)
            _resign(manifest, secret)

        expect("executable outside allowlist", "UPD_PACK_EXEC",
               make_case(smuggled_exec, "smuggled-exec"))

        def size_drift(case_root: Path) -> None:
            index = rel_index(case_root)

            def mutate(document: dict) -> None:
                document["releases"][0]["pack_size"] += 1

            _mutate_json(index, mutate)
            _resign(index, secret)

        def tar_escape(case_root: Path) -> None:
            # A hostile tar whose member name escapes the target dir. The manifest
            # still describes a legitimate release, so only the tar-level guard
            # can stop this. pack_format/size/hash are rewritten to stay coherent.
            index = rel_index(case_root)
            raw = io.BytesIO()
            with tarfile.open(fileobj=raw, mode="w", format=tarfile.GNU_FORMAT) as archive:
                payload = b"#!/bin/sh\necho pwned\n"
                info = tarfile.TarInfo("../evil.sh")
                info.size = len(payload)
                info.mode = 0o644
                info.mtime = 0
                archive.addfile(info, io.BytesIO(payload))
            body = gzip.compress(raw.getvalue(), mtime=0)
            rel_pack(case_root).write_bytes(body)
            document = json.loads(index.read_text(encoding="utf-8"))
            release = document["releases"][0]
            release["pack_format"] = "tar.gz"
            release["pack_size"] = len(body)
            release["pack_sha256"] = hashlib.sha256(body).hexdigest()
            index.write_bytes((json.dumps(document, indent=2, sort_keys=True) + "\n").encode())
            _resign(index, secret)
            manifest = rel_manifest(case_root)
            _mutate_json(manifest, lambda doc: doc.__setitem__("pack_format", "tar.gz"))
            _resign(manifest, secret)

        expect("tar member escaping the target dir", "UPD_PATH_ESCAPE",
               make_case(tar_escape, "tar-escape"))

        def unknown_platform(case_root: Path) -> None:
            index = rel_index(case_root)

            def mutate(document: dict) -> None:
                document["releases"][0]["arch"] = "x86_64"

            _mutate_json(index, mutate)
            _resign(index, secret)

        expect("index lacks this platform/arch", "UPD_MANIFEST_SCHEMA",
               make_case(unknown_platform, "unknown-platform"))

        expect("declared size mismatch", "UPD_SIZE",
               make_case(size_drift, "size-drift"))

        def http_error_case() -> None:
            fetch(index_url + "?fail=500", {"127.0.0.1"})

        expect("fault injection: 500", "UPD_HTTP", http_error_case)

        def truncated_pack() -> None:
            run_chain(index_url, public, ctx, root / "work-truncate",
                      faults={"pack": "fail=truncate&at=64"})

        expect("truncated pack body", "UPD_NET", truncated_pack)

        def truncated_index() -> None:
            run_chain(index_url, public, ctx, root / "work-truncate-index",
                      faults={"index": "fail=truncate&at=32"})

        expect("truncated index body", "UPD_NET", truncated_index)

        def corrupted_index() -> None:
            run_chain(index_url, public, ctx, root / "work-corrupt",
                      faults={"index": "fail=corrupt&at=16"})

        expect("corrupt index body", "UPD_SIG_INVALID", corrupted_index)

        def throttled_source() -> None:
            run_chain(index_url, public, ctx, root / "work-slow",
                      faults={"pack": "slow&bps=4000000"})

        check("throttled source still verifies", throttled_source)

        if verbose:
            print("-- ed25519 --")

        def ed_vectors() -> None:
            if keys.ed25519._selftest() != 0:
                raise VerifyError("UPD_SIG_INVALID", "RFC 8032 vectors failed")

        check("RFC 8032 vectors", ed_vectors)

        def interop() -> None:
            notes = _interop_with_node(secret)
            if verbose:
                for note in notes:
                    print(f"     {note}")

        check("interop with Node/OpenSSL", interop)

        for extra in servers:
            extra.shutdown()
            extra.server_close()
        httpd.shutdown()
        httpd.server_close()

    total = passed + len(failures)
    print(f"\nselftest: {passed}/{total} passed")
    if failures:
        for failure in failures:
            print(f"  - {failure}")
        return 1
    return 0


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="verify-update-pack.py",
        description="Verify a Maestro update chain exactly as the shell must.",
    )
    parser.add_argument("--index-url", help="absolute URL of index-<platform>-<arch>.json")
    parser.add_argument("--pubkey", help="pinned public key JSON")
    parser.add_argument("--platform", default="macos", choices=pack.PLATFORMS)
    parser.add_argument("--arch", default="aarch64", choices=pack.ARCHES)
    parser.add_argument("--shell-version", default="0.0.1")
    parser.add_argument("--contract-version", default=None,
                        help="default: detected from contracts/commands.yaml")
    parser.add_argument("--db-schema", default=None,
                        help="default: detected from docs/MANIFEST.md")
    parser.add_argument("--seen-seq", type=int, default=None,
                        help="highest index seq this install has accepted")
    parser.add_argument("--workdir", default=None, help="where files are extracted")
    parser.add_argument("--allow-host", action="append", default=[],
                        help="extra allowlisted host (repeatable)")
    parser.add_argument("--selftest", action="store_true", help="run the full negative matrix")
    args = parser.parse_args(argv)

    if args.selftest:
        return selftest()

    if not args.index_url or not args.pubkey:
        parser.error("--index-url and --pubkey are required (or use --selftest)")

    repo = Path(__file__).resolve().parents[2]
    contract = args.contract_version or pack.detect_contract_version(repo)
    db_schema = args.db_schema or pack.detect_db_schema(repo)
    ctx = {
        "platform": args.platform,
        "arch": args.arch,
        "shell_version": args.shell_version,
        "contract_version": contract,
        "db_schema": db_schema,
        "seen_seq": args.seen_seq,
    }
    allowed = DEFAULT_ALLOWED_HOSTS | set(args.allow_host)
    workdir = Path(args.workdir) if args.workdir else Path(tempfile.mkdtemp(prefix="maestro-pack-"))
    try:
        result = run_chain(args.index_url, keys.load_public(Path(args.pubkey)), ctx, workdir, allowed)
    except VerifyError as exc:
        print(f"REJECTED {exc.code}: {exc.message}", file=sys.stderr)
        return 1
    except keys.KeyError_ as exc:
        print(f"REJECTED UPD_SIG_INVALID: {exc}", file=sys.stderr)
        return 1
    print(f"OK {result['release_id']} {result['runtime_version']} "
          f"({result['pack_format']}, {result['files']} files, {result['pack_bytes']} bytes)")
    print(f"extracted: {result['extract_dir']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
