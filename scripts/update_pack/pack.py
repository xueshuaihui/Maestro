#!/usr/bin/env python3
"""Build a Maestro runtime pack, its signed manifest and the channel index.

Implements UPD-001 §5 (layout), §5.2 (manifest), §5.3 (index) and §10.1
(draft-equivalent output), with one deliberate simplification:

    the pack is assembled and compressed *deterministically* (sorted entries,
    mtime 0, uid/gid 0) so that two builds of the same inputs produce the same
    bytes. That is what makes "verify the hash you published" meaningful during
    development, and it keeps the negative tests honest (a flipped byte is the
    only difference between a good and a bad pack).

Layout produced under `--out` (which the local source serves verbatim):

    stable/<platform>/<arch>/index-<platform>-<arch>.json(+.sig)
    releases/<release_id>/manifest-<platform>-<arch>.json(+.sig)
    releases/<release_id>/pack-<platform>-<arch>.tar.(zst|gz)

The index is written last and only after every artifact it references exists,
mirroring the GitHub draft→publish discipline: a client that reads the index
never sees a partially uploaded release.
"""
from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import json
import os
import re
import shutil
import sys
import tarfile
import tempfile
from datetime import datetime, timezone
from pathlib import Path

from . import keys, version

INDEX_SCHEMA = "maestro.update.index/1"
MANIFEST_SCHEMA = "maestro.runtime.manifest/1"

MAX_FILES = 20000
MAX_FILE_BYTES = 128 * 1024 * 1024
MAX_TOTAL_BYTES = 512 * 1024 * 1024
MAX_PATH_LEN = 200
CHUNK = 1024 * 1024

PLATFORMS = ("macos", "windows", "linux")
ARCHES = ("aarch64", "x86_64")

_WINDOWS_RESERVED = {
    "con", "prn", "aux", "nul",
    *(f"com{i}" for i in range(1, 10)),
    *(f"lpt{i}" for i in range(1, 10)),
}
_FORBIDDEN_CHARS = set('<>:"|?*\\')


class PackError(Exception):
    """Raised for any build-time contract violation."""


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(CHUNK), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _now() -> str:
    epoch = os.environ.get("SOURCE_DATE_EPOCH")
    moment = (
        datetime.fromtimestamp(int(epoch), tz=timezone.utc)
        if epoch
        else datetime.now(timezone.utc)
    )
    return moment.strftime("%Y-%m-%dT%H:%M:%SZ")


def _read_first(path: Path, pattern: str) -> str | None:
    if not path.exists():
        return None
    match = re.search(pattern, path.read_text(encoding="utf-8"), re.MULTILINE)
    return match.group(1) if match else None


def detect_contract_version(repo: Path) -> str:
    value = _read_first(repo / "contracts/commands.yaml", r"^contract_version:\s*(\S+)\s*$")
    if not value:
        raise PackError("cannot read contract_version from contracts/commands.yaml")
    return value


def detect_runtime_version(repo: Path) -> str:
    value = _read_first(repo / "src-tauri/desktop/Cargo.toml", r'^version\s*=\s*"([^"]+)"')
    return value or "0.0.0-dev"


def detect_db_schema(repo: Path) -> str:
    """Highest schema version reachable by the repo's migrations.

    The desktop shell stamps `DB_SCHEMA_VERSION` from the same files at build
    time (`src-tauri/desktop/build.rs`), so reading `docs/MANIFEST.md` here would
    make the packer drift from the shell whenever the manifest lags a migration —
    that produces packs the shell rejects with `UPD_DB_SCHEMA`. Mirror the
    build-script rule, then fall back to the manifest only if migrations are
    unreadable.
    """
    latest: tuple[int, str] | None = None
    migrations = repo / "migrations"
    if migrations.is_dir():
        for path in sorted(migrations.glob("*.sql")):
            name = path.name
            digits = ""
            for char in name:
                if not char.isdigit():
                    break
                digits += char
            if not digits:
                continue
            stem = name[: -len(".sql")] if name.endswith(".sql") else name
            tail = stem.split("_", 1)[1] if "_" in stem else ""
            if tail == "initial":
                version = "1.2.0"
            elif tail.startswith("v1_"):
                target = tail.rsplit("_to_", 1)[-1]
                parts = target[len("v1_"):].split("_") if target.startswith("v1_") else target.split("_")
                minor = parts[0] if parts else ""
                patch = parts[1] if len(parts) > 1 else "0"
                version = f"1.{minor}.{patch}"
            else:
                continue
            if latest is None or _semver_key(version) > _semver_key(latest[1]):
                latest = (int(digits), version)
    if latest is not None:
        return latest[1]
    value = _read_first(repo / "docs/MANIFEST.md", r"^-\s*Database schema:\s*(\S+)\s*$")
    return value or "0.0.0"


def _semver_key(version: str) -> tuple[int, ...]:
    parts = []
    for part in version.split("."):
        digits = ""
        for char in part:
            if not char.isdigit():
                break
            digits += char
        parts.append(int(digits or 0))
    return tuple(parts)


def validate_relative_path(rel: str) -> None:
    """Reject anything that could escape the pack root or break Windows."""
    if not rel or rel.startswith("/"):
        raise PackError(f"path must be relative: {rel!r}")
    if len(rel) > MAX_PATH_LEN:
        raise PackError(f"path too long ({len(rel)} > {MAX_PATH_LEN}): {rel!r}")
    if "\\" in rel:
        raise PackError(f"backslashes are not allowed in pack paths: {rel!r}")
    for char in rel:
        if ord(char) < 32 or ord(char) == 127:
            raise PackError(f"control character in pack path: {rel!r}")
        if char in _FORBIDDEN_CHARS:
            raise PackError(f"forbidden character {char!r} in pack path: {rel!r}")
    parts = rel.split("/")
    for part in parts:
        if part in ("", ".", ".."):
            raise PackError(f"path escapes or degenerates: {rel!r}")
        if part.endswith(" ") or part.endswith("."):
            raise PackError(f"Windows-hostile path segment: {rel!r}")
        if part.split(".")[0].lower() in _WINDOWS_RESERVED:
            raise PackError(f"Windows reserved name in path: {rel!r}")


def _collect(root: Path, prefix: str, files: dict[str, Path]) -> None:
    if not root.exists():
        raise PackError(f"source directory does not exist: {root}")
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames.sort()
        for name in sorted(filenames):
            if name in (".DS_Store", "Thumbs.db"):
                continue
            full = Path(dirpath) / name
            if full.is_symlink():
                raise PackError(f"symlinks are not allowed in packs: {full}")
            rel = prefix + "/" + full.relative_to(root).as_posix()
            validate_relative_path(rel)
            if rel in files:
                raise PackError(f"duplicate pack path: {rel}")
            files[rel] = full


def _tar_bytes(files: dict[str, Path], modes: dict[str, int]) -> bytes:
    """Deterministic tar: sorted names, mtime 0, uid/gid 0, no ownership names."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.GNU_FORMAT) as archive:
        for rel in sorted(files):
            info = archive.gettarinfo(str(files[rel]), arcname=rel)
            info.mtime = 0
            info.uid = info.gid = 0
            info.uname = info.gname = ""
            info.mode = modes[rel]
            info.type = tarfile.REGTYPE
            info.linkname = ""
            with files[rel].open("rb") as handle:
                archive.addfile(info, handle)
    return buffer.getvalue()


def _compress(raw: bytes, fmt: str) -> bytes:
    if fmt == "tar.gz":
        out = io.BytesIO()
        # mtime=0 keeps gzip deterministic (no timestamp in the header).
        with gzip.GzipFile(fileobj=out, mode="wb", compresslevel=9, mtime=0) as gz:
            gz.write(raw)
        return out.getvalue()
    if fmt == "tar.zst":
        try:
            from compression import zstd  # Python 3.14+
        except ImportError as exc:  # pragma: no cover - depends on interpreter
            raise PackError(
                "this python has no compression.zstd; use --compress gzip or Python >= 3.14"
            ) from exc
        return zstd.compress(raw, 10)
    raise PackError(f"unsupported --compress value: {fmt!r}")


def _check_binary_matches_platform(path: Path, platform: str, arch: str) -> None:
    """Refuse to ship a daemon binary built for a different OS/CPU.

    Wrong-architecture packs are otherwise indistinguishable from good ones until
    the moment the app restarts and the daemon will not exec (UPD-001 §11), which
    is the most expensive possible time to find out.
    """
    head = path.read_bytes()[: 64] if path.stat().st_size >= 4 else b""
    if len(head) < 4:
        raise PackError(f"--daemon-bin {path} is too small to be an executable")
    expected: dict[str, tuple[str, str]] = {
        "macos": ("macho", arch),
        "linux": ("elf", arch),
        "windows": ("pe", arch),
    }
    want_format, want_arch = expected[platform]

    if head[:4] in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe"):
        found_format = "macho"
        cputype = int.from_bytes(head[4:8], "little")
        found_arch = {0x0100000C: "aarch64", 0x01000007: "x86_64"}.get(cputype, "unknown")
    elif head[:4] == b"\xca\xfe\xba\xbe":
        found_format = "macho"
        found_arch = "universal"
    elif head[:4] == b"\x7fELF":
        found_format = "elf"
        machine = int.from_bytes(head[18:20], "little") if len(head) >= 20 else 0
        found_arch = {183: "aarch64", 62: "x86_64"}.get(machine, "unknown")
    elif head[:2] == b"MZ":
        found_format = "pe"
        found_arch = "unknown"
        if len(head) >= 64:
            pe_offset = int.from_bytes(head[0x3C:0x40], "little")
            try:
                with path.open("rb") as handle:
                    handle.seek(pe_offset)
                    signature = handle.read(6)
                if signature[:4] == b"PE\0\0":
                    machine = int.from_bytes(signature[4:6], "little")
                    found_arch = {0xAA64: "aarch64", 0x8664: "x86_64"}.get(machine, "unknown")
            except OSError:
                pass
    else:
        raise PackError(
            f"--daemon-bin {path} is not a Mach-O/ELF/PE executable "
            f"(first bytes {head[:4]!r}); pass --allow-stub-daemon for a test stub"
        )

    if found_format != want_format:
        raise PackError(
            f"--daemon-bin is a {found_format} binary but the pack targets {platform}"
        )
    if found_arch not in (want_arch, "universal"):
        raise PackError(
            f"--daemon-bin is built for {found_arch} but the pack targets {platform}/{arch}"
        )


def _choose_format(requested: str) -> str:
    if requested == "auto":
        try:
            import compression.zstd  # noqa: F401
        except ImportError:
            return "tar.gz"
        return "tar.zst"
    if requested in ("zstd", "tar.zst"):
        return "tar.zst"
    if requested in ("gzip", "tar.gz"):
        return "tar.gz"
    raise PackError(f"--compress must be auto|zstd|gzip, got {requested!r}")


def _write_json(path: Path, document: dict) -> bytes:
    payload = (json.dumps(document, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode(
        "utf-8"
    )
    path.write_bytes(payload)
    return payload


def build(args: argparse.Namespace) -> int:
    repo = Path(args.repo_root).resolve()
    out = Path(args.out).resolve()
    if args.channel != "stable":
        raise PackError(
            f"channel {args.channel!r} is reserved: this build only supports 'stable' "
            "(UPD-001 §10.2)"
        )
    if args.platform not in PLATFORMS:
        raise PackError(f"--platform must be one of {PLATFORMS}")
    if args.arch not in ARCHES:
        raise PackError(f"--arch must be one of {ARCHES}")

    runtime_version = args.runtime_version or detect_runtime_version(repo)
    contract_version = args.contract_version or detect_contract_version(repo)
    min_shell = args.min_shell or runtime_version
    db_min = args.db_min or detect_db_schema(repo)
    db_max = args.db_max or db_min
    db_target = args.db_target or db_min

    for name, value in (
        ("runtime-version", runtime_version),
        ("contract_version", contract_version),
        ("min-shell", min_shell),
        ("db-min", db_min),
        ("db-max", db_max),
        ("db-target", db_target),
    ):
        version.parse(value)  # raises VersionError with a precise message

    tag = args.platform + "-" + args.arch
    web_dir = Path(args.web_dir).resolve() if args.web_dir else repo / "src/dist/web"
    if not (web_dir / "index.html").is_file():
        raise PackError(f"{web_dir}/index.html is missing; run `pnpm --dir src build` first")

    files: dict[str, Path] = {}
    modes: dict[str, int] = {}
    _collect(web_dir, "web", files)
    for rel in files:
        modes[rel] = 0o644
    if files.get("web/index.html") is None:
        raise PackError("manifest would be missing web/index.html")

    if args.content_dir:
        content_root = Path(args.content_dir).resolve()
        before = set(files)
        _collect(content_root, "content", files)
        for rel in set(files) - before:
            modes[rel] = 0o644

    daemon_rel = None
    if args.daemon_bin:
        daemon_path = Path(args.daemon_bin).resolve()
        if not daemon_path.is_file():
            raise PackError(f"--daemon-bin does not exist: {daemon_path}")
        if not args.allow_stub_daemon:
            _check_binary_matches_platform(daemon_path, args.platform, args.arch)
        daemon_rel = "bin/maestro-daemon" + (".exe" if args.platform == "windows" else "")
        if daemon_rel in files:
            raise PackError(f"duplicate pack path: {daemon_rel}")
        files[daemon_rel] = daemon_path
        modes[daemon_rel] = 0o755

    # Size and count budgets (UPD-001 §8: zip-bomb / abuse limits).
    if len(files) > MAX_FILES:
        raise PackError(f"pack has {len(files)} files (limit {MAX_FILES})")
    total = 0
    for rel, path in files.items():
        size = path.stat().st_size
        if size > MAX_FILE_BYTES:
            raise PackError(f"{rel} is {size} bytes (limit {MAX_FILE_BYTES})")
        total += size
    if total > MAX_TOTAL_BYTES:
        raise PackError(f"pack payload is {total} bytes (limit {MAX_TOTAL_BYTES})")

    index_path = out / "stable" / args.platform / args.arch / f"index-{tag}.json"
    seq = args.seq
    if seq is None:
        seq = 1
        if index_path.exists():
            try:
                seq = int(json.loads(index_path.read_text(encoding="utf-8"))["seq"]) + 1
            except Exception:  # noqa: BLE001 - a corrupt previous index restarts at 1
                seq = 1
    if seq < 1:
        raise PackError("--seq must be >= 1")

    stamp = _now()
    release_id = args.release_id or f"rt-{stamp[:10].replace('-', '')}-{seq}-{args.git_sha or 'nogit'}"
    release_dir = out / "releases" / release_id
    if release_dir.exists() and not args.force:
        raise PackError(f"{release_dir} already exists; bump --seq or pass --force")

    fmt = _choose_format(args.compress)
    ext = ".tar.zst" if fmt == "tar.zst" else ".tar.gz"
    # `{release_id}` lets one command produce a self-consistent index without a
    # two-pass build: the id is only known after `--seq`/date resolution.
    base_url = args.base_url.replace("{release_id}", release_id).rstrip("/")
    if not re.match(r"^https?://[^/]+", base_url):
        raise PackError("--base-url must be an absolute http(s) URL, e.g. http://127.0.0.1:8787")

    secret = keys.load_secret(Path(args.key))
    if args.key_id and args.key_id != secret["key_id"]:
        raise PackError(
            f"--key-id {args.key_id!r} does not match the key file ({secret['key_id']!r})"
        )

    # Assemble into a temp dir on the same filesystem, then move into place.
    out.mkdir(parents=True, exist_ok=True)
    staging = Path(tempfile.mkdtemp(prefix=".pack-", dir=out))
    try:
        manifest = {
            "schema": MANIFEST_SCHEMA,
            "release_id": release_id,
            "runtime_version": runtime_version,
            "contract_version": contract_version,
            "min_shell_version": min_shell,
            "db_schema": {"min": db_min, "max": db_max, "target": db_target},
            "platform": args.platform,
            "arch": args.arch,
            "pack_format": fmt,
            "created_at": stamp,
            "entrypoints": {"web_index": "web/index.html"},
            "files": [],
        }
        if daemon_rel:
            manifest["entrypoints"]["daemon"] = daemon_rel
        for rel in sorted(files):
            manifest["files"].append(
                {
                    "path": rel,
                    "size": files[rel].stat().st_size,
                    "sha256": _sha256_file(files[rel]),
                    "mode": f"{modes[rel]:04o}",
                }
            )

        manifest_name = f"manifest-{tag}.json"
        manifest_bytes = _write_json(staging / manifest_name, manifest)
        keys.write_signature(
            staging / (manifest_name + ".sig"),
            secret["key_id"],
            keys.sign_bytes(secret, manifest_bytes),
        )

        raw = _tar_bytes(files, modes)
        pack_bytes = _compress(raw, fmt)
        pack_name = f"pack-{tag}{ext}"
        (staging / pack_name).write_bytes(pack_bytes)

        index_doc = {
            "schema": INDEX_SCHEMA,
            "channel": args.channel,
            "seq": seq,
            "generated_at": stamp,
            "min_shell_version": min_shell,
            "releases": [
                {
                    "release_id": release_id,
                    "runtime_version": runtime_version,
                    "contract_version": contract_version,
                    "min_shell_version": min_shell,
                    "db_schema": {"min": db_min, "max": db_max, "target": db_target},
                    "platform": args.platform,
                    "arch": args.arch,
                    "pack_format": fmt,
                    "manifest_url": f"{base_url}/{manifest_name}",
                    "manifest_sig_url": f"{base_url}/{manifest_name}.sig",
                    "pack_url": f"{base_url}/{pack_name}",
                    "pack_size": len(pack_bytes),
                    "pack_sha256": hashlib.sha256(pack_bytes).hexdigest(),
                    "notes_url": args.notes_url or "",
                }
            ],
        }
        index_name = f"index-{tag}.json"
        index_bytes = _write_json(staging / index_name, index_doc)
        keys.write_signature(
            staging / (index_name + ".sig"),
            secret["key_id"],
            keys.sign_bytes(secret, index_bytes),
        )

        release_dir.mkdir(parents=True, exist_ok=args.force)
        if args.force and release_dir.exists():
            for stale in release_dir.iterdir():
                stale.unlink()
        for name in (manifest_name, manifest_name + ".sig", pack_name):
            shutil.move(str(staging / name), str(release_dir / name))

        index_dir = index_path.parent
        index_dir.mkdir(parents=True, exist_ok=True)
        # Index last: until it lands, no client can see this release.
        shutil.move(str(staging / index_name), str(index_path))
        shutil.move(str(staging / (index_name + ".sig")), str(Path(str(index_path) + ".sig")))
    finally:
        shutil.rmtree(staging, ignore_errors=True)

    print(f"release_id : {release_id}")
    print(f"runtime    : {runtime_version} (contract {contract_version}, min shell {min_shell})")
    print(f"db schema  : {db_min}..{db_max} target {db_target}")
    print(f"pack       : {release_dir / pack_name} ({len(pack_bytes)} bytes, {fmt})")
    print(f"index      : {index_path}")
    print(f"pack sha256: {index_doc['releases'][0]['pack_sha256']}")
    print(f"key        : {secret['key_id']}")
    return 0


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="build-update-pack.py",
        description="Assemble a signed Maestro runtime pack + manifest + channel index.",
    )
    parser.add_argument("--platform", required=True, choices=PLATFORMS)
    parser.add_argument("--arch", required=True, choices=ARCHES)
    parser.add_argument("--out", required=True, help="output root served by the update source")
    parser.add_argument("--base-url", required=True, help="absolute URL prefix for this release")
    parser.add_argument("--key", required=True, help="secret key JSON (see update_pack.keys)")
    parser.add_argument("--key-id", default=None, help="assert the key id recorded in signatures")
    parser.add_argument("--web-dir", default=None, help="default: src/dist/web")
    parser.add_argument("--daemon-bin", default=None, help="optional daemon binary to ship")
    parser.add_argument(
        "--allow-stub-daemon", action="store_true",
        help="skip the Mach-O/ELF/PE platform check (shell-script stubs in tests)",
    )
    parser.add_argument("--content-dir", default=None, help="optional content/ tree")
    parser.add_argument("--runtime-version", default=None)
    parser.add_argument("--contract-version", default=None)
    parser.add_argument("--min-shell", default=None)
    parser.add_argument("--db-min", default=None)
    parser.add_argument("--db-max", default=None)
    parser.add_argument("--db-target", default=None)
    parser.add_argument("--release-id", default=None)
    parser.add_argument("--notes-url", default=None)
    parser.add_argument("--seq", type=int, default=None, help="default: previous index seq + 1")
    parser.add_argument("--channel", default="stable")
    parser.add_argument("--compress", default="auto", choices=("auto", "zstd", "gzip"))
    parser.add_argument("--force", action="store_true", help="overwrite an existing release dir")
    parser.add_argument("--git-sha", default=None, help="short sha recorded in release ids")
    parser.add_argument(
        "--repo-root",
        default=str(Path(__file__).resolve().parents[2]),
        help="repository root used to detect versions",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    try:
        return build(args)
    except (PackError, keys.KeyError_, version.VersionError) as exc:
        print(f"build-update-pack: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
