#!/usr/bin/env python3
"""Local update source for development (UPD-001 §10.6).

Serves the exact tree `build-update-pack.py` writes:

    stable/<platform>/<arch>/index-<platform>-<arch>.json(+.sig)
    releases/<release_id>/manifest-…json(+.sig), pack-….tar.zst

plus three things a real CDN gives you and a naive `python3 -m http.server`
does not:

  * `Accept-Ranges` + `206 Partial Content`, so resume logic is exercised;
  * fault injection over query parameters, so the client's failure paths can be
    replayed on demand instead of only in production:

        ?fail=500                 server error
        ?fail=404                 missing artifact
        ?fail=truncate&at=1048576 close the connection after N bytes
        ?fail=corrupt&at=4096     flip one byte at offset N
        ?fail=slow&bps=65536      throttle to N bytes/second
        ?fail=delay&ms=800        sleep before sending the body

  * loopback-only binding by default; refusing `0.0.0.0` prevents the "dev
    update source left running on the office LAN" accident.

This server never verifies anything: it is deliberately untrusted, which is the
point — the client must reject bad bytes even when the source is friendly.
"""
from __future__ import annotations

import argparse
import os
import re
import sys
import time
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlparse

CONTENT_TYPES = {
    ".json": "application/json",
    ".sig": "application/json",
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".mjs": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".svg": "image/svg+xml",
    ".ico": "image/x-icon",
    ".woff2": "font/woff2",
    ".zst": "application/octet-stream",
    ".gz": "application/octet-stream",
    ".tar": "application/x-tar",
}
CHUNK = 64 * 1024


def _content_type(path: Path) -> str:
    name = path.name
    if name.endswith(".tar.zst"):
        return "application/zstd"
    if name.endswith(".tar.gz"):
        return "application/gzip"
    return CONTENT_TYPES.get(path.suffix.lower(), "application/octet-stream")


class UpdateSourceHandler(BaseHTTPRequestHandler):
    server_version = "maestro-dev-update-source/1"
    protocol_version = "HTTP/1.1"
    root: Path = Path(".")

    # -- helpers ---------------------------------------------------------
    def _resolve(self) -> Path | None:
        parsed = urlparse(self.path)
        raw = unquote(parsed.path)
        if "\x00" in raw:
            return None
        clean = os.path.normpath(raw).lstrip(os.sep)
        if clean.startswith("..") or clean == ".":
            return None
        candidate = (self.root / clean).resolve()
        try:
            candidate.relative_to(self.root.resolve())
        except ValueError:
            return None
        return candidate if candidate.is_file() else None

    def _faults(self) -> dict[str, list[str]]:
        return parse_qs(urlparse(self.path).query)

    def _int_fault(self, faults: dict[str, list[str]], key: str, default: int) -> int:
        """Fault parameters are typed by hand during debugging: never crash on them."""
        raw = (faults.get(key) or [""])[0]
        try:
            return int(raw)
        except (TypeError, ValueError):
            return default

    def _send_error(self, status: HTTPStatus) -> None:
        body = f"{status.value} {status.phrase}\n".encode()
        self.send_response(status)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def log_message(self, fmt: str, *args) -> None:  # noqa: A003 - stdlib name
        sys.stderr.write("[update-source] " + (fmt % args) + "\n")

    # -- request handling ------------------------------------------------
    def do_HEAD(self) -> None:  # noqa: N802 - stdlib naming
        self._handle(body=False)

    def do_GET(self) -> None:  # noqa: N802 - stdlib naming
        self._handle(body=True)

    def _handle(self, body: bool) -> None:
        faults = self._faults()
        fail = (faults.get("fail") or [""])[0]

        if fail == "500":
            return self._send_error(HTTPStatus.INTERNAL_SERVER_ERROR)
        if fail == "404":
            return self._send_error(HTTPStatus.NOT_FOUND)
        if fail == "delay":
            time.sleep(max(0, self._int_fault(faults, "ms", 500)) / 1000.0)

        path = self._resolve()
        if path is None:
            return self._send_error(HTTPStatus.NOT_FOUND)

        payload = path.read_bytes()
        if fail == "truncate":
            at = self._int_fault(faults, "at", len(payload) // 2)
            at = max(0, min(at, len(payload)))
            self._send_headers(path, len(payload), accept_ranges=True)
            if body:
                self.wfile.write(payload[:at])
                self.wfile.flush()
            self.close_connection = True
            return
        if fail == "corrupt":
            at = self._int_fault(faults, "at", len(payload) // 2)
            if 0 <= at < len(payload):
                mutated = bytearray(payload)
                mutated[at] ^= 0xFF
                payload = bytes(mutated)

        start, end = 0, len(payload) - 1
        status = HTTPStatus.OK
        range_header = self.headers.get("Range")
        if range_header and not fail:
            match = re.match(r"^bytes=(\d*)-(\d*)$", range_header.strip())
            if match:
                if match.group(1):
                    start = int(match.group(1))
                    end = int(match.group(2)) if match.group(2) else len(payload) - 1
                else:  # suffix range: last N bytes
                    start = max(0, len(payload) - int(match.group(2) or 0))
                if start >= len(payload) or start > end:
                    self.send_response(HTTPStatus.REQUESTED_RANGE_NOT_SATISFIABLE)
                    self.send_header("Content-Range", f"bytes */{len(payload)}")
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                end = min(end, len(payload) - 1)
                status = HTTPStatus.PARTIAL_CONTENT

        chunk = payload[start : end + 1]
        self._send_headers(path, len(chunk), accept_ranges=True, status=status,
                           total=len(payload), start=start, end=end)
        if not body or self.command == "HEAD":
            return
        if fail == "slow":
            bps = max(1, self._int_fault(faults, "bps", 65536))
            for offset in range(0, len(chunk), CHUNK):
                self.wfile.write(chunk[offset : offset + CHUNK])
                self.wfile.flush()
                time.sleep(len(chunk[offset : offset + CHUNK]) / bps)
            return
        self.wfile.write(chunk)

    def _send_headers(self, path: Path, length: int, accept_ranges: bool,
                      status: HTTPStatus = HTTPStatus.OK, total: int | None = None,
                      start: int = 0, end: int = 0) -> None:
        self.send_response(status)
        self.send_header("Content-Type", _content_type(path))
        self.send_header("Content-Length", str(length))
        self.send_header("Cache-Control", "no-store")
        if accept_ranges:
            self.send_header("Accept-Ranges", "bytes")
        if status == HTTPStatus.PARTIAL_CONTENT and total is not None:
            self.send_header("Content-Range", f"bytes {start}-{end}/{total}")
        self.end_headers()


def make_server(root: Path, port: int = 8787, bind: str = "127.0.0.1") -> ThreadingHTTPServer:
    if bind not in ("127.0.0.1", "::1", "localhost"):
        raise ValueError(
            f"refusing to bind {bind!r}: the dev update source is loopback-only"
        )
    handler = type("BoundUpdateSourceHandler", (UpdateSourceHandler,), {"root": Path(root)})
    return ThreadingHTTPServer((bind, port), handler)


def serve(root: Path, port: int = 8787, bind: str = "127.0.0.1") -> ThreadingHTTPServer:
    server = make_server(root, port, bind)
    print(f"serving {Path(root).resolve()} at http://{bind}:{server.server_port}/", flush=True)
    print("fault injection: ?fail=500|404|truncate|corrupt|slow|delay", flush=True)
    return server


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="dev-update-server.py",
        description="Loopback-only static source for Maestro runtime packs, with fault injection.",
    )
    parser.add_argument("--root", required=True, help="directory produced by build-update-pack.py")
    parser.add_argument("--port", type=int, default=8787)
    parser.add_argument("--bind", default="127.0.0.1")
    args = parser.parse_args(argv)

    root = Path(args.root)
    if not root.is_dir():
        print(f"dev-update-server: {root} is not a directory", file=sys.stderr)
        return 1
    try:
        server = serve(root, args.port, args.bind)
    except OSError as exc:
        print(f"dev-update-server: cannot bind {args.bind}:{args.port}: {exc}", file=sys.stderr)
        return 1
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
