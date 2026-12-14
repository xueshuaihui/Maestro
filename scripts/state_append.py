#!/usr/bin/env python3
"""Append-only task state event writer for PROC-001 (P-001).

Writes exactly one immutable event file per state transition::

    docs/tasks/state/<TASK-ID>/<NNNN>-<op>.json   (NNNN = zero-padded seq)

Authority: docs/46_任务事务成本优化与快速推进方案.md (PROC-001 v1.2)
  * section 3.1  — event chain invariants
  * section 4.2  — claim event field shape
  * section 5    — state_append.py script row
  * section 9    — P-001 acceptance: dry-run a valid claim for TASK-I1.1-008

Local-only, no network access, no dependency installation. Exit codes:
  0 success, 2 validation / argument error, 3 filesystem IO error.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_PATH = ROOT / ".maestro" / "schemas" / "task-state-event.schema.json"
DEFAULT_STATE_DIR = ROOT / "docs" / "tasks" / "state"
DEFAULT_TASKS_YAML = ROOT / "docs" / "tasks" / "tasks.yaml"

OPS = ("claim", "pcr", "complete", "release", "takeover")
CLAIM_OPS = ("claim", "takeover")
COMPLETE_REQUIRED = ("merge_commit_sha", "verified_head_sha", "gate_ref")

EXIT_OK = 0
EXIT_VALIDATION = 2
EXIT_IO = 3


class EventValidationError(Exception):
    """Bad arguments, schema violation, or broken event-chain invariant (exit 2)."""


class EventIOError(Exception):
    """Filesystem / subprocess IO failure (exit 3)."""


def _missing(name: str) -> str:
    """Explicit, deterministic placeholder — never a random uuid or timestamp."""
    return f"<MISSING:{name}>"


# --------------------------------------------------------------------------- #
# schema validation
# --------------------------------------------------------------------------- #
def load_validator():
    """Return a Draft 2020-12 validator; import is guarded with a clear error."""
    try:
        from jsonschema import Draft202012Validator, FormatChecker
    except ImportError as exc:  # pragma: no cover - depends on environment
        raise EventValidationError(
            "jsonschema is not installed in this Python environment; install it "
            "in the environment (do NOT pip install into the repo) before running "
            "scripts/state_append.py"
        ) from exc
    try:
        schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    except OSError as exc:
        raise EventIOError(f"cannot read schema {SCHEMA_PATH}: {exc}") from exc
    except json.JSONDecodeError as exc:
        raise EventIOError(f"schema {SCHEMA_PATH} is not valid JSON: {exc}") from exc
    return Draft202012Validator(schema, format_checker=FormatChecker())


def validate_schema(event: dict[str, Any], validator=None) -> None:
    """Validate one event dict; raise EventValidationError with all reasons."""
    validator = validator or load_validator()
    errors = sorted(validator.iter_errors(event), key=lambda e: list(e.absolute_path))
    if errors:
        lines = [
            f"  - {'.'.join(str(p) for p in err.absolute_path) or '<root>'}: {err.message}"
            for err in errors
        ]
        raise EventValidationError(
            "event failed task-state-event.schema.json validation:\n" + "\n".join(lines)
        )


# --------------------------------------------------------------------------- #
# git / event chain helpers
# --------------------------------------------------------------------------- #
def is_known_commit(sha: Any, repo_root: Path = ROOT) -> bool:
    """True when `sha` resolves to a commit object in the local repository."""
    if not isinstance(sha, str) or not sha or sha.startswith("<"):
        return False
    try:
        result = subprocess.run(
            ["git", "-C", str(repo_root), "cat-file", "-e", f"{sha}^{{commit}}"],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=30,
        )
    except (OSError, subprocess.SubprocessError):
        return False
    return result.returncode == 0


def read_events(state_dir: Path, task_id: str) -> list[tuple[Path, dict[str, Any]]]:
    """Read all existing event files for a task, ordered by filename."""
    task_dir = state_dir / task_id
    if not task_dir.exists():
        return []
    if not task_dir.is_dir():
        raise EventIOError(f"state path is not a directory: {task_dir}")
    events: list[tuple[Path, dict[str, Any]]] = []
    for path in sorted(task_dir.glob("*.json")):
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except OSError as exc:
            raise EventIOError(f"cannot read event file {path}: {exc}") from exc
        except json.JSONDecodeError as exc:
            raise EventIOError(f"event file {path} is not valid JSON: {exc}") from exc
        if not isinstance(data, dict):
            raise EventIOError(f"event file {path} does not contain a JSON object")
        events.append((path, data))
    return events


def check_invariants(
    events: list[tuple[Path, dict[str, Any]]],
    op: str,
    seq: int,
    event: dict[str, Any],
    repo_root: Path = ROOT,
    verify_base_sha: bool = True,
) -> None:
    """Enforce PROC-001 section 3.1 event-chain invariants before appending."""
    task_id = event.get("task_id", "<unknown>")

    # 1. no duplicate seq, no gaps, no jumps.
    seqs = [e.get("seq") for _, e in events]
    if seq in seqs:
        raise EventValidationError(f"{task_id}: duplicate seq {seq}; event already exists")
    if seqs:
        ordered = sorted(int(s) for s in seqs if isinstance(s, int))
        if ordered != list(range(1, max(ordered) + 1)):
            raise EventValidationError(f"{task_id}: existing event chain has gaps: {ordered}")
        expected = max(ordered) + 1
        if seq != expected:
            raise EventValidationError(
                f"{task_id}: seq jump rejected: expected {expected}, got {seq}"
            )
    elif seq != 1:
        raise EventValidationError(f"{task_id}: first event must have seq 1, got {seq}")

    # PROC-001 section 4.2 example uses seq=1 for claim, while section 3.1 item 1
    # says "claim 为偶数序号起点". We follow the concrete section 4.2 example
    # (also section 2 flow: 0001-claim.json). P-001 pins this in tests.
    # Only the initial claim starts the chain; takeover (section 14) is an
    # epoch+1 follow-up event and therefore keeps the next sequence number.
    if op == "claim" and seq != 1:
        raise EventValidationError(
            f"{task_id}: claim must start the chain at seq 1 (PROC-001 section 4.2), got {seq}"
        )

    # 2. claim_epoch strictly increases across claim/takeover events.
    if op in CLAIM_OPS:
        prior_epochs = [
            int(e.get("claim_epoch", 0))
            for _, e in events
            if e.get("op") in CLAIM_OPS and isinstance(e.get("claim_epoch"), int)
        ]
        current = event.get("claim_epoch")
        if not isinstance(current, int) or current < 1:
            raise EventValidationError(f"{task_id}: claim_epoch must be an integer >= 1")
        if prior_epochs and current <= max(prior_epochs):
            raise EventValidationError(
                f"{task_id}: claim_epoch {current} is not strictly greater than "
                f"prior epoch {max(prior_epochs)}"
            )

    # 3. base_sha must be a commit known to this repository.
    if verify_base_sha and not is_known_commit(event.get("base_sha"), repo_root):
        raise EventValidationError(
            f"{task_id}: base_sha {event.get('base_sha')!r} is not a known commit "
            f"in {repo_root}"
        )


# --------------------------------------------------------------------------- #
# event construction / output
# --------------------------------------------------------------------------- #
def build_event(args: argparse.Namespace) -> dict[str, Any]:
    """Build the event from CLI args + inline --data; no silent random values."""
    data: dict[str, Any] = {}
    if args.data:
        try:
            parsed = json.loads(args.data)
        except json.JSONDecodeError as exc:
            raise EventValidationError(f"--data is not valid JSON: {exc}") from exc
        if not isinstance(parsed, dict):
            raise EventValidationError("--data must be a JSON object")
        data = parsed

    event: dict[str, Any] = {
        "schema_version": 2,
        "op": args.op,
        "seq": args.seq,
        "task_id": args.task,
        "claim_id": data.get("claim_id", _missing("claim_id")),
        "claim_epoch": data.get("claim_epoch", 0),
        "owner_machine": data.get("owner_machine", _missing("owner_machine")),
        "base_sha": args.base_sha or data.get("base_sha", _missing("base_sha")),
        "tier": data.get("tier", _missing("tier")),
        "tier_reason": data.get("tier_reason", _missing("tier_reason")),
        "task_spec_sha256": data.get("task_spec_sha256", _missing("task_spec_sha256")),
        "plan": data.get("plan", {}),
        "dor_selfcheck": data.get("dor_selfcheck", {}),
        "claimed_at_utc": data.get("claimed_at_utc", _missing("claimed_at_utc")),
    }
    # Section 4.2 includes worktree_id; keep it when supplied.
    if "worktree_id" in data:
        event["worktree_id"] = data["worktree_id"]
    if args.op == "complete":
        for key in COMPLETE_REQUIRED:
            event[key] = data.get(key, _missing(key))
    # Pass through ledger-style extra fields untouched (schema is tolerant).
    for key, value in data.items():
        event.setdefault(key, value)
    return event


def event_path(state_dir: Path, task_id: str, op: str, seq: int) -> Path:
    return state_dir / task_id / f"{seq:04d}-{op}.json"


def emit(event: dict[str, Any], path: Path | None, dry_run: bool) -> None:
    """Print the event (dry-run) or persist it once; never overwrite."""
    text = json.dumps(event, ensure_ascii=False, indent=2) + "\n"
    if dry_run:
        # Dry-run prints exactly the JSON a real run would write to disk.
        sys.stdout.write(text)
        return
    assert path is not None
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        raise EventIOError(f"cannot create directory {path.parent}: {exc}") from exc
    if path.exists():
        raise EventIOError(f"refusing to overwrite existing event file: {path}")
    try:
        path.write_text(text, encoding="utf-8")
    except OSError as exc:
        raise EventIOError(f"cannot write event file {path}: {exc}") from exc
    print(f"wrote {path}")


# --------------------------------------------------------------------------- #
# modes
# --------------------------------------------------------------------------- #
def run_append(args: argparse.Namespace) -> int:
    if not args.task or not args.op:
        raise EventValidationError("--task and --op are required in append mode")
    if args.seq < 1:
        raise EventValidationError("--seq must be >= 1")
    validator = load_validator()
    event = build_event(args)
    validate_schema(event, validator)
    state_dir = Path(args.state_dir)
    events = read_events(state_dir, args.task)
    check_invariants(events, args.op, args.seq, event, Path(args.repo_root))
    # Self-check: re-validate after invariants (cheap, catches accidental mutation).
    validate_schema(event, validator)
    path = None if args.dry_run else event_path(state_dir, args.task, args.op, args.seq)
    emit(event, path, args.dry_run)
    return EXIT_OK


def run_import(args: argparse.Namespace) -> int:
    """Project every status=claimed task in tasks.yaml into a claim event."""
    src = Path(args.from_tasks_yaml)
    try:
        import yaml
    except ImportError as exc:  # pragma: no cover - depends on environment
        raise EventValidationError(
            "PyYAML is not installed; cannot --import from tasks.yaml. Install "
            "PyYAML in the environment (do NOT add a dependency file to the repo)."
        ) from exc
    try:
        catalog = yaml.safe_load(src.read_text(encoding="utf-8"))
    except OSError as exc:
        raise EventIOError(f"cannot read tasks.yaml {src}: {exc}") from exc
    except yaml.YAMLError as exc:
        raise EventIOError(f"tasks.yaml {src} is not valid YAML: {exc}") from exc
    if not isinstance(catalog, dict) or not isinstance(catalog.get("tasks"), list):
        raise EventIOError(f"tasks.yaml {src} has no 'tasks' list")

    validator = load_validator()
    state_dir = Path(args.state_dir)
    emitted = 0
    for task in catalog["tasks"]:
        if not isinstance(task, dict) or task.get("status") != "claimed":
            continue
        claim = task.get("claim") or {}
        client = task.get("client_validation") or {}
        scenarios = [
            s.get("scenario_id")
            for s in (client.get("scenarios") or [])
            if isinstance(s, dict) and s.get("scenario_id")
        ]
        # Deterministic, explicitly-labelled legacy projection (no random values).
        event: dict[str, Any] = {
            "schema_version": 2,
            "op": "claim",
            "seq": 1,
            "task_id": task.get("task_id", _missing("task_id")),
            "claim_id": claim.get("claim_id", _missing("claim_id")),
            "claim_epoch": claim.get("claim_epoch", 0),
            "owner_machine": claim.get("owner_machine", _missing("owner_machine")),
            "base_sha": claim.get("base_sha", _missing("base_sha")),
            "tier": "C",
            "tier_reason": "legacy import from tasks.yaml; tier not re-evaluated",
            "task_spec_sha256": claim.get("task_spec_sha256", _missing("task_spec_sha256")),
            "plan": {"client_validation": {"scenarios": scenarios}},
            "dor_selfcheck": {
                "verdict": "PASS (legacy import)",
                "digest": "legacy-import-from-tasks.yaml",
                "conflicts": [],
            },
            "claimed_at_utc": claim.get("claimed_at_utc", _missing("claimed_at_utc")),
        }
        validate_schema(event, validator)
        # Legacy base_sha may predate the current shallow clone; trust the old
        # ledger for import rather than re-verifying a possibly GC'd commit.
        check_invariants(
            read_events(state_dir, event["task_id"]),
            "claim", 1, event, Path(args.repo_root), verify_base_sha=False,
        )
        path = None if args.dry_run else event_path(state_dir, event["task_id"], "claim", 1)
        emit(event, path, args.dry_run)
        emitted += 1
    if emitted == 0:
        print("no status=claimed tasks found in tasks.yaml; nothing to import")
    return EXIT_OK


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Append a PROC-001 task state event (claim/pcr/complete/release/takeover)."
    )
    parser.add_argument("--task", help="TASK-ID, e.g. TASK-I1.1-008")
    parser.add_argument("--op", choices=OPS, help="state transition operation")
    parser.add_argument("--seq", type=int, default=1, help="event sequence (default: 1)")
    parser.add_argument(
        "--data", help="inline JSON object supplying event fields (no random defaults)"
    )
    parser.add_argument(
        "--state-dir", default=str(DEFAULT_STATE_DIR),
        help="event root directory (default: docs/tasks/state)",
    )
    parser.add_argument(
        "--base-sha", help="explicit base_sha override (useful for dry-run)"
    )
    parser.add_argument(
        "--dry-run", action="store_true", help="print event JSON only; do not write files"
    )
    parser.add_argument(
        "--import", dest="do_import", action="store_true",
        help="migration: project status=claimed tasks from tasks.yaml into claim events",
    )
    parser.add_argument(
        "--from-tasks-yaml", default=str(DEFAULT_TASKS_YAML),
        help="source tasks.yaml for --import",
    )
    parser.add_argument(
        "--repo-root", default=str(ROOT),
        help="repository used for base_sha commit verification (default: this repo)",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        if args.do_import:
            return run_import(args)
        if not args.task or not args.op:
            raise EventValidationError("--task and --op are required (or use --import)")
        return run_append(args)
    except EventValidationError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_VALIDATION
    except EventIOError as exc:
        print(f"IO ERROR: {exc}", file=sys.stderr)
        return EXIT_IO


if __name__ == "__main__":
    sys.exit(main())
