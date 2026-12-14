#!/usr/bin/env python3
"""Generate and verify the single PROC-001 gate evidence file (P-004).

Authority: docs/46_任务事务成本优化与快速推进方案.md (PROC-001 v1.2)
  * section 3.4 — input fingerprint definition; evidence converges to gate.json
  * section 4.3 — evidence/gate.json shape and invariants
  * section 5   — scripts/gate_record.py script row
  * section 9   — P-004 acceptance: fingerprint insensitive to ledger edits,
                  sensitive to src/ edits (bidirectional test)
  * AGENT_EXECUTION_GUIDE.md section 6 — head SHA change invalidates evidence
    only when the input fingerprint changes

FINGERPRINT DEFINITION (exact and deterministic — pinned here and in tests):

  inputs   = every file under src/ , src-tauri/ (any path component named
             `target` is excluded), contracts/ , migrations/ , plus the
             root-level Cargo.lock (silently skipped when absent)
  blob_sha = git blob SHA-1 of the file bytes:

                 sha1(b"blob " + str(len(data)).encode("ascii") + b"\\0" + data)

             byte-for-byte equivalent to `git hash-object --stdin` (without -w).
             Computed in-process: no subprocess, no network, no repo required.
  entries  = sorted((relative_posix_path, blob_sha) for each input file)
  digest   = sha256 of the concatenation, for each entry in sorted order, of

                 path.encode("utf-8") + b"\\0" + blob_sha.encode("ascii") + b"\\n"

  Ledger files, session logs, result.json and summary.md are NOT inputs, so
  edits to them never invalidate verification evidence.

Exit codes: 0 ok / check passed, 1 check failed, 2 argument or record
validation error, 3 filesystem IO error. Local-only, no dependency install.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUT = ROOT / "evidence" / "gate.json"

INPUT_DIRS = ("src", "src-tauri", "contracts", "migrations")
INPUT_FILES = ("Cargo.lock",)
EXCLUDED_COMPONENT = "target"  # only inside src-tauri/

# PROC-001 section 4.3: real_client_operation is always required (section 3.5)
# and code_review is the other universal gate; tier A/B add more via
# --required-method. Duplicates (multiple rounds) are allowed.
DEFAULT_REQUIRED_METHODS = ("code_review", "real_client_operation")
GATE_EXTRA_FIELDS = ("role", "session", "round", "scenarios", "screenshots")

SHA_RE = re.compile(r"^[0-9a-fA-F]{7,64}$")
FINGERPRINT_RE = re.compile(r"^[0-9a-f]{64}$")

EXIT_OK = 0
EXIT_CHECK_FAIL = 1
EXIT_ARGUMENT = 2
EXIT_IO = 3


class GateArgumentError(Exception):
    """Bad CLI arguments or invalid record construction (exit 2)."""


class GateCheckError(Exception):
    """Reserved for check-mode failures reported directly by run_check."""


class GateIOError(Exception):
    """Filesystem read/write failure (exit 3)."""


# --------------------------------------------------------------------------- #
# input fingerprint
# --------------------------------------------------------------------------- #
def git_blob_sha(data: bytes) -> str:
    """Return the git blob object id for `data` (git hash-object --stdin)."""
    header = b"blob " + str(len(data)).encode("ascii") + b"\x00"
    return hashlib.sha1(header + data).hexdigest()


def collect_inputs(root: Path) -> list[Path]:
    """Return the sorted, de-duplicated set of files that enter the fingerprint."""
    selected: dict[str, Path] = {}
    for dirname in INPUT_DIRS:
        base = root / dirname
        if not base.exists():
            continue  # e.g. Cargo.lock may live only under src-tauri/
        if not base.is_dir():
            raise GateIOError(f"input path is not a directory: {base}")
        for path in base.rglob("*"):
            if not path.is_file():
                continue
            rel = path.relative_to(root)
            if rel.parts[0] == "src-tauri" and EXCLUDED_COMPONENT in rel.parts[1:]:
                continue
            selected[rel.as_posix()] = path
    for filename in INPUT_FILES:
        path = root / filename
        if path.is_file():
            selected[path.relative_to(root).as_posix()] = path
    return [selected[key] for key in sorted(selected)]


def compute_fingerprint(root: Path) -> str:
    """Compute the PROC-001 section 3.4 input fingerprint of `root`."""
    try:
        entries: list[tuple[str, str]] = []
        for path in collect_inputs(root):
            entries.append(
                (path.relative_to(root).as_posix(), git_blob_sha(path.read_bytes()))
            )
    except OSError as exc:
        raise GateIOError(f"cannot read fingerprint inputs under {root}: {exc}") from exc
    entries.sort()  # (path, blob_sha) lexicographic order — deterministic
    digest = hashlib.sha256()
    for path, blob_sha in entries:
        digest.update(path.encode("utf-8"))
        digest.update(b"\x00")
        digest.update(blob_sha.encode("ascii"))
        digest.update(b"\n")
    return digest.hexdigest()


# --------------------------------------------------------------------------- #
# gate.json construction / validation
# --------------------------------------------------------------------------- #
def parse_gate(spec: str) -> dict[str, Any]:
    """Parse `METHOD:VERDICT[,key=value ...]` (repeat --gate for more gates).

    `scenarios` / `screenshots` are pipe-separated lists; `round` is an int.
    """
    parts = [item.strip() for item in spec.split(",") if item.strip()]
    if not parts or ":" not in parts[0]:
        raise GateArgumentError(f"--gate {spec!r}: expected METHOD:VERDICT[,key=value ...]")
    method, verdict = (item.strip() for item in parts[0].split(":", 1))
    if not method or not verdict:
        raise GateArgumentError(f"--gate {spec!r}: method and verdict must be non-empty")
    gate: dict[str, Any] = {"method": method, "verdict": verdict}
    for item in parts[1:]:
        if "=" not in item:
            raise GateArgumentError(f"--gate {spec!r}: expected key=value in {item!r}")
        key, value = (piece.strip() for piece in item.split("=", 1))
        if key not in GATE_EXTRA_FIELDS:
            raise GateArgumentError(
                f"--gate {spec!r}: unknown field {key!r}; allowed: "
                + ", ".join(GATE_EXTRA_FIELDS)
            )
        if key == "round":
            try:
                gate[key] = int(value)
            except ValueError as exc:
                raise GateArgumentError(f"--gate {spec!r}: round must be an integer") from exc
        elif key in ("scenarios", "screenshots"):
            gate[key] = [piece.strip() for piece in value.split("|") if piece.strip()]
        else:
            gate[key] = value
    return gate


def load_record(path: Path) -> dict[str, Any]:
    """Read gate.json; any IO/JSON/shape problem is an IO error (exit 3)."""
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise GateIOError(f"gate file does not exist: {path}") from exc
    except OSError as exc:
        raise GateIOError(f"cannot read gate file {path}: {exc}") from exc
    except json.JSONDecodeError as exc:
        raise GateIOError(f"gate file {path} is not valid JSON: {exc}") from exc
    if not isinstance(data, dict):
        raise GateIOError(f"gate file {path} does not contain a JSON object")
    return data


def validate_record(
    record: dict[str, Any],
    *,
    current_fp: str,
    required_methods: tuple[str, ...],
    expected_head: str | None = None,
    expected_task: str | None = None,
    expected_fp: str | None = None,
) -> list[str]:
    """Return every PROC-001 section 4.3 / section 3.4 invariant violation."""
    problems: list[str] = []

    task_id = record.get("task_id")
    if not isinstance(task_id, str) or not task_id.strip():
        problems.append("task_id must be a non-empty string")
    elif expected_task is not None and task_id != expected_task:
        problems.append(f"task_id is {task_id!r}, expected {expected_task!r}")

    head = record.get("pr_head_sha")
    if not isinstance(head, str) or not SHA_RE.fullmatch(head):
        problems.append("pr_head_sha must be a 7-64 char hex sha")
    elif expected_head is not None and head.lower() != expected_head.lower():
        problems.append(f"pr_head_sha is {head!r}, expected {expected_head!r}")

    fingerprint = record.get("fingerprint")
    if not isinstance(fingerprint, str) or not FINGERPRINT_RE.fullmatch(fingerprint):
        problems.append("fingerprint must be a 64-char lowercase sha256 hex digest")
    elif fingerprint != current_fp:
        problems.append(
            f"fingerprint drifted: recorded {fingerprint}, current inputs {current_fp}"
        )
    if expected_fp is not None and expected_fp != current_fp:
        problems.append(
            f"--expected fingerprint {expected_fp} does not match current inputs {current_fp}"
        )

    gates = record.get("gates")
    if not isinstance(gates, list) or not gates:
        problems.append("gates must be a non-empty list")
        gates = []
    methods: set[str] = set()
    client_verdicts: list[str] = []
    for index, gate in enumerate(gates):
        if not isinstance(gate, dict):
            problems.append(f"gates[{index}] must be an object")
            continue
        method = gate.get("method")
        verdict = gate.get("verdict")
        if not isinstance(method, str) or not method.strip():
            problems.append(f"gates[{index}].method must be a non-empty string")
            continue
        methods.add(method)
        if not isinstance(verdict, str) or not verdict.strip():
            problems.append(f"gates[{index}].verdict must be a non-empty string")
        elif method == "real_client_operation":
            client_verdicts.append(verdict.strip().lower())
        for field in GATE_EXTRA_FIELDS:
            if field not in gate:
                continue
            value = gate[field]
            if field == "round" and (not isinstance(value, int) or isinstance(value, bool)):
                problems.append(f"gates[{index}].round must be an integer")
            elif field in ("scenarios", "screenshots") and (
                not isinstance(value, list) or not all(isinstance(v, str) for v in value)
            ):
                problems.append(f"gates[{index}].{field} must be a list of strings")
            elif field in ("role", "session") and not isinstance(value, str):
                problems.append(f"gates[{index}].{field} must be a string")

    for method in required_methods:
        if method not in methods:
            problems.append(f"required gate method missing: {method}")
    for verdict in client_verdicts:
        if verdict == "not_applicable":
            problems.append("real_client_operation must never be not_applicable")

    carried = record.get("carried_over_from")
    if carried is not None:
        if not isinstance(carried, str) or not SHA_RE.fullmatch(carried):
            problems.append("carried_over_from must be a 7-64 char hex sha")
        else:
            if isinstance(head, str) and carried.lower() == head.lower():
                problems.append("carried_over_from must refer to a previous head, not the current one")
            if fingerprint != current_fp:
                problems.append(
                    "carried_over_from requires the fingerprint to match current inputs"
                )
    return problems


def format_problems(problems: list[str]) -> str:
    return "\n  - ".join(problems)


# --------------------------------------------------------------------------- #
# modes
# --------------------------------------------------------------------------- #
def run_record(args: argparse.Namespace, required_methods: tuple[str, ...]) -> int:
    if not args.task:
        raise GateArgumentError("--task is required with --record")
    if not args.head:
        raise GateArgumentError("--head is required with --record")
    if not SHA_RE.fullmatch(args.head):
        raise GateArgumentError("--head must be a 7-64 char hex sha")
    if not args.gate:
        raise GateArgumentError("--gate is required with --record (repeatable)")

    root = Path(args.root)
    out = Path(args.out)
    current_fp = compute_fingerprint(root)

    carried: str | None = None
    if args.carried_over_from is not None:
        if not SHA_RE.fullmatch(args.carried_over_from):
            raise GateArgumentError("--carried-over-from must be a 7-64 char hex sha")
        previous = load_record(out)  # no record => cannot prove fingerprint equality
        if args.carried_over_from.lower() != str(previous.get("pr_head_sha", "")).lower():
            raise GateArgumentError(
                "--carried-over-from must equal the pr_head_sha in the existing gate.json"
            )
        if previous.get("fingerprint") != current_fp:
            raise GateArgumentError(
                "--carried-over-from requires an unchanged fingerprint; inputs changed"
            )
        carried = args.carried_over_from

    record: dict[str, Any] = {
        "task_id": args.task,
        "pr_head_sha": args.head,
        "fingerprint": current_fp,
        "gates": [parse_gate(spec) for spec in args.gate],
    }
    if carried is not None:
        record["carried_over_from"] = carried

    problems = validate_record(record, current_fp=current_fp, required_methods=required_methods)
    if problems:
        raise GateArgumentError("invalid gate record:\n  - " + format_problems(problems))

    text = json.dumps(record, ensure_ascii=False, indent=2) + "\n"
    if args.dry_run:
        sys.stdout.write(text)
        return EXIT_OK
    try:
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8")
    except OSError as exc:
        raise GateIOError(f"cannot write gate file {out}: {exc}") from exc
    print(f"wrote {out} (fingerprint={current_fp})")
    return EXIT_OK


def run_check(args: argparse.Namespace, required_methods: tuple[str, ...]) -> int:
    if args.expected is not None and not FINGERPRINT_RE.fullmatch(args.expected):
        raise GateArgumentError("--expected must be a 64-char lowercase sha256 hex digest")
    if args.head is not None and not SHA_RE.fullmatch(args.head):
        raise GateArgumentError("--head must be a 7-64 char hex sha")

    record = load_record(Path(args.out))
    current_fp = compute_fingerprint(Path(args.root))
    problems = validate_record(
        record,
        current_fp=current_fp,
        required_methods=required_methods,
        expected_head=args.head,
        expected_task=args.task,
        expected_fp=args.expected,
    )
    if problems:
        print("gate_record check: FAIL")
        for problem in problems:
            print(f"  - {problem}")
        return EXIT_CHECK_FAIL
    print(f"gate_record check: PASS (fingerprint={current_fp})")
    return EXIT_OK


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Generate/verify evidence/gate.json and compute the PROC-001 input fingerprint."
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--record", action="store_true", help="generate/update gate.json")
    mode.add_argument("--check", action="store_true", help="validate gate.json (exit 1 on failure)")
    mode.add_argument(
        "--fingerprint", dest="fingerprint_only", action="store_true",
        help="print the current input fingerprint only",
    )
    parser.add_argument("--task", help="TASK-ID, e.g. TASK-I1.1-008")
    parser.add_argument("--head", help="PR head sha; required by --record, optional cross-check in --check")
    parser.add_argument(
        "--gate", action="append", default=[],
        metavar="METHOD:VERDICT[,key=value ...]",
        help="gate verdict; repeatable (e.g. --gate code_review:PASS,role=code_reviewer,round=1)",
    )
    parser.add_argument(
        "--carried-over-from",
        help="previous head sha; permitted only when the fingerprint is unchanged",
    )
    parser.add_argument("--expected", help="check only: expected 64-hex fingerprint")
    parser.add_argument(
        "--required-method", dest="required_methods", action="append",
        help="override the default required gate methods (default: code_review, real_client_operation)",
    )
    parser.add_argument("--out", default=str(DEFAULT_OUT), help=f"gate.json path (default: {DEFAULT_OUT})")
    parser.add_argument("--root", default=str(ROOT), help="tree root used for fingerprint (default: this repo)")
    parser.add_argument("--dry-run", action="store_true", help="print instead of writing gate.json")
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        if args.fingerprint_only:
            print(compute_fingerprint(Path(args.root)))
            return EXIT_OK
        required = tuple(args.required_methods) if args.required_methods else DEFAULT_REQUIRED_METHODS
        if any(not method.strip() for method in required):
            raise GateArgumentError("--required-method must be a non-empty method name")
        if args.record:
            return run_record(args, required)
        if args.check:
            return run_check(args, required)
        raise GateArgumentError("one of --record, --check or --fingerprint is required")
    except GateArgumentError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_ARGUMENT
    except GateIOError as exc:
        print(f"IO ERROR: {exc}", file=sys.stderr)
        return EXIT_IO


if __name__ == "__main__":
    sys.exit(main())
