#!/usr/bin/env python3
"""Read-only PROC-001 event-chain / ledger validator (P-006, shadow mode).

Authority: docs/46_任务事务成本优化与快速推进方案.md
  * section 3.1 - append-only event invariants (schema, seq, epoch, base_sha)
  * section 5   - ``state_validate`` job is state-branch only and seconds-fast
  * section 9   - P-006 acceptance: state PR runs one job in <= 60s

This script never writes and never touches the network.  It reads event JSON
files under ``docs/tasks/state/<TASK-ID>/<NNNN>-<op>.json`` and the migration
ledger, then reports PASS/FAIL plus machine-readable JSON.  An empty state
directory is a valid SHADOW-period result (``no events``).

Exit codes: 0 PASS, 1 validation FAIL, 2 argument/usage error, 3 IO error.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_STATE_DIR = ROOT / "docs" / "tasks" / "state"
DEFAULT_LEDGER = ROOT / "docs" / "iterations" / "PROC-001-migration-ledger.md"
SCHEMA_PATH = ROOT / ".maestro" / "schemas" / "task-state-event.schema.json"

EXIT_PASS = 0
EXIT_FAIL = 1
EXIT_USAGE = 2
EXIT_IO = 3

EVENT_FILE_RE = re.compile(r"^(\d{4})-([a-z]+)\.json$")
OPS = frozenset({"claim", "pcr", "complete", "release", "takeover"})
CLAIM_OPS = frozenset({"claim", "takeover"})
ISO_DATE_RE = re.compile(
    r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$"
)
DASH_ONLY = frozenset({"", "-", "—", "--"})


class UsageError(Exception):
    """Bad argument or unmet precondition (exit 2)."""


class IOFailure(Exception):
    """Unreadable file / failed local git command (exit 3)."""


# --------------------------------------------------------------------------- #
# schema validation (schema file is authoritative; jsonschema is optional)
# --------------------------------------------------------------------------- #
def load_schema(path: Path) -> dict[str, Any]:
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise IOFailure(f"cannot read schema {path}: {exc}") from exc
    try:
        schema = json.loads(text)
    except json.JSONDecodeError as exc:
        raise IOFailure(f"schema {path} is not valid JSON: {exc}") from exc
    if not isinstance(schema, dict):
        raise IOFailure(f"schema {path} is not a JSON object")
    return schema


def _resolve_ref(schema: dict[str, Any], ref: str) -> dict[str, Any] | None:
    if not ref.startswith("#/"):
        return None
    node: Any = schema
    for token in ref[2:].split("/"):
        token = token.replace("~1", "/").replace("~0", "~")
        if not isinstance(node, dict) or token not in node:
            return None
        node = node[token]
    return node if isinstance(node, dict) else None


def _fallback_schema_errors(
    value: Any, schema: dict[str, Any], root: dict[str, Any], path: str = "$"
) -> list[str]:
    """Validate the subset of Draft 2020-12 used by task-state-event.schema.json.

    Kept dependency-free so the state-branch CI job runs in seconds without a
    pip install; when jsonschema is present it is used instead.
    """
    errors: list[str] = []
    if "$ref" in schema:
        target = _resolve_ref(root, str(schema["$ref"]))
        if target is None:
            return [f"{path}: unresolved $ref {schema['$ref']!r}"]
        return _fallback_schema_errors(value, target, root, path)

    if "const" in schema and value != schema["const"]:
        errors.append(f"{path}: must equal {schema['const']!r}")
    if "enum" in schema and value not in schema["enum"]:
        errors.append(f"{path}: {value!r} is not one of {schema['enum']!r}")

    expected = schema.get("type")
    if expected is not None:
        allowed = expected if isinstance(expected, list) else [expected]
        def matches(kind: str) -> bool:
            if kind == "object":
                return isinstance(value, dict)
            if kind == "array":
                return isinstance(value, list)
            if kind == "string":
                return isinstance(value, str)
            if kind == "integer":
                return isinstance(value, int) and not isinstance(value, bool)
            if kind == "number":
                return isinstance(value, (int, float)) and not isinstance(value, bool)
            if kind == "boolean":
                return isinstance(value, bool)
            if kind == "null":
                return value is None
            return True
        if not any(matches(kind) for kind in allowed):
            errors.append(f"{path}: expected type {expected!r}, got {type(value).__name__}")
            return errors

    if isinstance(value, str):
        if "minLength" in schema and len(value) < int(schema["minLength"]):
            errors.append(f"{path}: shorter than minLength {schema['minLength']}")
        if schema.get("format") == "date-time" and not ISO_DATE_RE.match(value):
            errors.append(f"{path}: {value!r} is not an ISO date-time")
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        if "minimum" in schema and value < schema["minimum"]:
            errors.append(f"{path}: {value!r} is below minimum {schema['minimum']}")

    if isinstance(value, dict):
        for required in schema.get("required", []):
            if required not in value:
                errors.append(f"{path}.{required}: required property is missing")
        properties = schema.get("properties", {})
        for key, item in value.items():
            if key in properties and isinstance(properties[key], dict):
                errors.extend(
                    _fallback_schema_errors(item, properties[key], root, f"{path}.{key}")
                )

    for clause in schema.get("allOf", []):
        if isinstance(clause, dict):
            errors.extend(_fallback_schema_errors(value, clause, root, path))
    if "if" in schema and isinstance(schema["if"], dict):
        condition = _fallback_schema_errors(value, schema["if"], root, path)
        branch = schema.get("then", {}) if not condition else schema.get("else", {})
        if isinstance(branch, dict):
            errors.extend(_fallback_schema_errors(value, branch, root, path))
    return errors


def validate_event_schema(event: dict[str, Any], schema: dict[str, Any]) -> list[str]:
    """Return schema error strings for one event; empty list means valid."""
    try:
        from jsonschema import Draft202012Validator, FormatChecker
    except ImportError:  # pragma: no cover - depends on environment
        return _fallback_schema_errors(event, schema)
    validator = Draft202012Validator(schema, format_checker=FormatChecker())
    errors = sorted(validator.iter_errors(event), key=lambda err: list(err.absolute_path))
    return [
        f"{'.'.join(str(p) for p in err.absolute_path) or '<root>'}: {err.message}"
        for err in errors
    ]


# --------------------------------------------------------------------------- #
# local git helpers (no network)
# --------------------------------------------------------------------------- #
def git_run(repo_root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            ["git", "-C", str(repo_root), *args],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            timeout=15,
            check=False,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        raise IOFailure(f"git command failed: {exc}") from exc


def is_ancestor(repo_root: Path, sha: str, ancestor_ref: str) -> tuple[bool, str]:
    exists = git_run(repo_root, "cat-file", "-e", f"{sha}^{{commit}}")
    if exists.returncode != 0:
        return False, "not a known commit in this repository"
    result = git_run(repo_root, "merge-base", "--is-ancestor", sha, ancestor_ref)
    if result.returncode != 0:
        return False, f"not an ancestor of {ancestor_ref}"
    return True, ""


def changed_paths(repo_root: Path, base_ref: str | None) -> list[str]:
    """Union of unstaged, staged and (when requested) PR-base committed diffs."""
    inside = git_run(repo_root, "rev-parse", "--is-inside-work-tree")
    if inside.returncode != 0 or inside.stdout.strip() != "true":
        raise UsageError(f"--changes-only requires a git repository: {repo_root}")
    paths: set[str] = set()
    for args in (("diff", "--name-only"), ("diff", "--cached", "--name-only")):
        result = git_run(repo_root, *args)
        if result.returncode != 0:
            raise IOFailure(f"git {' '.join(args)} failed: {result.stderr.strip()}")
        paths.update(line.strip() for line in result.stdout.splitlines() if line.strip())

    base = (base_ref or os.environ.get("GITHUB_BASE_REF") or "").strip()
    if base:
        remote = git_run(
            repo_root, "rev-parse", "--verify", "--quiet", f"refs/remotes/origin/{base}"
        )
        ref = f"origin/{base}" if remote.returncode == 0 else base
        result = git_run(repo_root, "diff", "--name-only", f"{ref}...HEAD")
        if result.returncode == 0:
            paths.update(line.strip() for line in result.stdout.splitlines() if line.strip())
    return sorted(paths)


def _is_under(path: Path, root: Path) -> bool:
    try:
        path.relative_to(root)
        return True
    except ValueError:
        return False


def classify_changes(
    paths: list[str], state_dir: Path, ledger: Path, repo_root: Path, problems: list[str]
) -> dict[str, Any]:
    state_rel = Path(os.path.relpath(state_dir, repo_root))
    ledger_rel = Path(os.path.relpath(ledger, repo_root))
    offenders = [
        raw for raw in paths
        if not (_is_under(Path(raw), state_rel) or Path(raw) == ledger_rel)
    ]
    state_only = not offenders
    if offenders:
        problems.append(
            "changes outside ledger/state: " + ", ".join(offenders)
            + " — run full jobs (full CI), not the state-only path"
        )
    return {
        "requested": True,
        "state_only": state_only,
        "changed_paths": paths,
        "offenders": offenders,
    }


# --------------------------------------------------------------------------- #
# event reading and chain invariants
# --------------------------------------------------------------------------- #
def read_events(
    state_dir: Path,
) -> tuple[list[tuple[Path, dict[str, Any], int, str]], list[str]]:
    problems: list[str] = []
    if not state_dir.exists():
        return [], problems
    if not state_dir.is_dir():
        raise UsageError(f"--state-dir is not a directory: {state_dir}")
    for stray in sorted(state_dir.glob("*.json")):
        problems.append(f"{stray.name}: event JSON must live under TASK-ID/")
    entries: list[tuple[Path, dict[str, Any], int, str]] = []
    for path in sorted(state_dir.glob("TASK-*/*.json")):
        match = EVENT_FILE_RE.match(path.name)
        if not match:
            problems.append(f"{path.parent.name}/{path.name}: unexpected event filename")
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except OSError as exc:
            raise IOFailure(f"cannot read event file {path}: {exc}") from exc
        try:
            data = json.loads(text)
        except json.JSONDecodeError as exc:
            problems.append(f"{path.parent.name}/{path.name}: invalid JSON ({exc.msg})")
            continue
        if not isinstance(data, dict):
            problems.append(f"{path.parent.name}/{path.name}: event is not a JSON object")
            continue
        entries.append((path, data, int(match.group(1)), match.group(2)))
    return entries, problems


def group_events(
    entries: list[tuple[Path, dict[str, Any], int, str]]
) -> dict[str, list[tuple[Path, dict[str, Any], int, str]]]:
    grouped: dict[str, list[tuple[Path, dict[str, Any], int, str]]] = {}
    for entry in entries:
        grouped.setdefault(entry[0].parent.name, []).append(entry)
    for items in grouped.values():
        items.sort(key=lambda item: item[2])
    return grouped


def validate_chain(
    grouped: dict[str, list[tuple[Path, dict[str, Any], int, str]]],
    schema: dict[str, Any],
    problems: list[str],
    verify_base_sha: bool,
    ancestor_ref: str,
    repo_root: Path,
) -> dict[str, dict[str, Any]]:
    """Validate schema + seq/epoch invariants; return replayed task states."""
    states: dict[str, dict[str, Any]] = {}
    for task, items in sorted(grouped.items()):
        seqs: list[int] = []
        epochs: list[int] = []
        state: dict[str, Any] = {"claim": None, "completion": None}

        for path, event, file_seq, file_op in items:
            label = f"{task}/{path.name}"
            for error in validate_event_schema(event, schema):
                problems.append(f"{label}: schema: {error}")
            if event.get("task_id") != task:
                problems.append(
                    f"{label}: task_id {event.get('task_id')!r} != directory {task!r}"
                )
            if event.get("op") != file_op:
                problems.append(
                    f"{label}: op {event.get('op')!r} disagrees with filename {file_op!r}"
                )
            seq = event.get("seq")
            if isinstance(seq, bool) or not isinstance(seq, int) or seq < 1:
                problems.append(f"{label}: seq must be an integer >= 1")
                seqs.append(-1)
            else:
                seqs.append(seq)
                if seq != file_seq:
                    problems.append(
                        f"{label}: seq {seq} disagrees with filename {file_seq:04d}"
                    )

            if verify_base_sha:
                sha = event.get("base_sha")
                if not isinstance(sha, str) or sha.strip() in DASH_ONLY:
                    problems.append(f"{label}: base_sha is missing")
                else:
                    ok, why = is_ancestor(repo_root, sha.strip(), ancestor_ref)
                    if not ok:
                        problems.append(f"{label}: base_sha {sha!r} {why}")

            op = event.get("op")
            epoch = event.get("claim_epoch")
            if op in CLAIM_OPS and isinstance(epoch, int) and not isinstance(epoch, bool):
                epochs.append(epoch)
            if op in CLAIM_OPS:
                state["claim"] = {
                    "claim_id": event.get("claim_id"),
                    "claim_epoch": epoch,
                    "owner_machine": event.get("owner_machine"),
                }
                state["completion"] = None
            elif op == "complete":
                if state["claim"] is None:
                    problems.append(f"{label}: complete without an active claim")
                state["completion"] = {
                    "merge_commit_sha": event.get("merge_commit_sha", ""),
                    "verified_head_sha": event.get("verified_head_sha", ""),
                    "gate_ref": event.get("gate_ref", ""),
                }
            elif op == "release":
                if state["claim"] is None:
                    problems.append(f"{label}: release without an active claim")
                state["claim"] = None
                state["completion"] = None

        if -1 in seqs:
            problems.append(f"{task}: invalid seq values prevent chain verification")
        else:
            ordered = sorted(seqs)
            if len(set(ordered)) != len(ordered):
                problems.append(f"{task}: duplicate seq values {ordered}")
            if ordered != list(range(1, len(ordered) + 1)):
                problems.append(f"{task}: seq chain has gaps/jumps: {ordered}")
            if items and items[0][3] != "claim":
                problems.append(f"{task}: first event must be claim, got {items[0][3]!r}")
        if epochs and epochs != sorted(set(epochs)):
            problems.append(f"{task}: claim_epoch must strictly increase: {epochs}")
        states[task] = state
    return states


# --------------------------------------------------------------------------- #
# ledger claim/complete consistency
# --------------------------------------------------------------------------- #
def _parse_int(value: str) -> int | None:
    try:
        return int(value.strip())
    except (TypeError, ValueError):
        return None


def parse_ledger(path: Path) -> dict[str, dict[str, Any]]:
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise IOFailure(f"cannot read ledger {path}: {exc}") from exc
    records: dict[str, dict[str, Any]] = {}
    header: dict[str, int] | None = None
    for raw in text.splitlines():
        line = raw.strip()
        if not (line.startswith("|") and line.endswith("|")):
            header = None
            continue
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        if "claim_id" in cells and "epoch" in cells:
            header = {name: index for index, name in enumerate(cells)}
            continue
        if header is None or all(set(cell) <= set("-: ") for cell in cells):
            continue

        def cell(name: str) -> str:
            index = header.get(name)
            return cells[index].strip() if index is not None and index < len(cells) else ""

        task = cell("任务") or cell("ID") or cell("task_id")
        claim_id = cell("claim_id").strip("`")
        if not task or task in {"任务", "ID"} or claim_id in DASH_ONLY:
            continue
        records.setdefault(task, {}).update(
            {
                "claim_id": claim_id,
                "epoch": _parse_int(cell("epoch")),
                "owner": cell("owner"),
                "base_sha": cell("base_sha"),
                "status": cell("状态"),
                "merge_sha": cell("Merge SHA"),
            }
        )

    detail_re = re.compile(
        r"^###\s+(P-\d+)[^\n]*claim 明细[^\n]*\n(.*?)(?=^###\s|\Z)", re.MULTILINE | re.DOTALL
    )
    for match in detail_re.finditer(text):
        task = match.group(1)
        body = match.group(2)
        claim = re.search(r"claim_id:\s*`?([^`；\s]+)", body)
        epoch = re.search(r"epoch:\s*(\d+)", body)
        owner = re.search(r"owner:\s*([^\s；,，]+)", body)
        record = records.setdefault(task, {})
        if claim:
            record["claim_id"] = claim.group(1).strip("`")
        if epoch:
            record["epoch"] = int(epoch.group(1))
        if owner:
            record["owner"] = owner.group(1)
    return records


def _sha_matches(recorded: Any, actual: Any) -> bool:
    left = str(recorded or "").strip().strip("`")
    right = str(actual or "").strip()
    if left in DASH_ONLY or not right:
        return True
    return left == right or left.startswith(right) or right.startswith(left)


def check_ledger_consistency(
    states: dict[str, dict[str, Any]],
    ledger: dict[str, dict[str, Any]],
    problems: list[str],
) -> None:
    """Compare replayed event claims/completions with ledger rows (EVENT period)."""
    for task, state in sorted(states.items()):
        record = ledger.get(task)
        if record is None:
            problems.append(f"{task}: event chain has no matching ledger claim record")
            continue
        claim = state["claim"]
        completion = state["completion"]
        if claim is None:
            if record.get("claim_id"):
                problems.append(f"{task}: ledger has a claim but event chain has none")
        else:
            for ledger_key, event_key in (("claim_id", "claim_id"), ("epoch", "claim_epoch")):
                recorded, actual = record.get(ledger_key), claim.get(event_key)
                if recorded is not None and actual is not None and str(recorded) != str(actual):
                    problems.append(
                        f"{task}: ledger {ledger_key}={recorded!r} != event {actual!r}"
                    )
            owner = record.get("owner")
            if owner and claim.get("owner_machine") and owner != claim["owner_machine"]:
                problems.append(
                    f"{task}: ledger owner={owner!r} != event owner={claim['owner_machine']!r}"
                )
        if completion is not None:
            if record.get("status") not in {"completed", "done"}:
                problems.append(f"{task}: event chain completed but ledger status is {record.get('status')!r}")
            if not _sha_matches(
                record.get("merge_sha"), completion.get("merge_commit_sha")
            ):
                problems.append(
                    f"{task}: ledger Merge SHA {record.get('merge_sha')!r} != event "
                    f"merge_commit_sha {completion.get('merge_commit_sha')!r}"
                )
        elif record.get("status") in {"completed", "done"}:
            problems.append(f"{task}: ledger says completed but event chain has no complete event")


# --------------------------------------------------------------------------- #
# result / CLI
# --------------------------------------------------------------------------- #
@dataclass
class Result:
    status: str
    exit_code: int
    mode: str
    message: str
    problems: list[str] = field(default_factory=list)
    events_count: int = 0
    checks: dict[str, Any] = field(default_factory=dict)
    changes_only: dict[str, Any] = field(
        default_factory=lambda: {"requested": False, "state_only": None, "changed_paths": []}
    )
    state_dir: str = ""
    ledger: str = ""

    def as_dict(self) -> dict[str, Any]:
        return {
            "status": self.status,
            "exit_code": self.exit_code,
            "mode": self.mode,
            "message": self.message,
            "events_count": self.events_count,
            "problems": self.problems,
            "checks": self.checks,
            "changes_only": self.changes_only,
            "state_dir": self.state_dir,
            "ledger": self.ledger,
        }


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Validate PROC-001 state events and migration ledger (read-only, shadow mode)."
    )
    parser.add_argument(
        "--state-dir", default=str(DEFAULT_STATE_DIR),
        help="event root directory (default: docs/tasks/state)",
    )
    parser.add_argument(
        "--ledger", default=str(DEFAULT_LEDGER),
        help="migration ledger path (default: docs/iterations/PROC-001-migration-ledger.md)",
    )
    parser.add_argument(
        "--changes-only", action="store_true",
        help="require git changes to be limited to the ledger/state directory",
    )
    parser.add_argument("--json", dest="as_json", action="store_true", help="emit one JSON object")
    parser.add_argument(
        "--repo-root", default=str(ROOT),
        help="repository used for --changes-only / --verify-base-sha (default: this repo)",
    )
    parser.add_argument(
        "--schema", default=str(SCHEMA_PATH),
        help="event schema path (default: .maestro/schemas/task-state-event.schema.json)",
    )
    parser.add_argument(
        "--verify-base-sha", action="store_true",
        help="additionally require each base_sha to be an ancestor of --ancestor-ref",
    )
    parser.add_argument(
        "--ancestor-ref", default="HEAD",
        help="git ref used by --verify-base-sha (default: HEAD)",
    )
    parser.add_argument(
        "--base-ref", default=None,
        help="PR base branch used by --changes-only (default: $GITHUB_BASE_REF)",
    )
    return parser


def run(args: argparse.Namespace) -> Result:
    state_dir = Path(args.state_dir).expanduser()
    ledger = Path(args.ledger).expanduser()
    repo_root = Path(args.repo_root).expanduser()
    schema = load_schema(Path(args.schema).expanduser())
    if not ledger.is_file():
        raise IOFailure(f"ledger not found or not a file: {ledger}")
    if args.verify_base_sha or args.changes_only:
        inside = git_run(repo_root, "rev-parse", "--is-inside-work-tree")
        if inside.returncode != 0 or inside.stdout.strip() != "true":
            raise UsageError(f"git repository required at --repo-root: {repo_root}")

    entries, problems = read_events(state_dir)
    grouped = group_events(entries)
    mode = "event" if entries else "shadow"
    states = validate_chain(
        grouped, schema, problems, args.verify_base_sha, args.ancestor_ref, repo_root
    )
    if entries:
        check_ledger_consistency(states, parse_ledger(ledger), problems)

    changes: dict[str, Any] = {
        "requested": False, "state_only": None, "changed_paths": []
    }
    if args.changes_only:
        changes = classify_changes(
            changed_paths(repo_root, args.base_ref), state_dir, ledger, repo_root, problems
        )

    ok = not problems
    if not entries:
        message = "shadow mode, no events"
    elif ok:
        message = f"validated {len(entries)} events across {len(grouped)} task(s)"
    else:
        message = f"{len(problems)} problem(s) in {len(entries)} events"
    if changes["requested"]:
        message += "; state-only changes" if changes["state_only"] else "; full CI required"

    def clean(*needles: str) -> bool:
        return not any(any(needle in problem for needle in needles) for problem in problems)

    checks: dict[str, Any] = {
        "schema": clean(": schema:"),
        "sequence": clean("seq"),
        "claim_epoch": clean("claim_epoch"),
        "base_sha": "skipped" if not args.verify_base_sha else clean("base_sha"),
        "ledger": clean("ledger") if entries else "skipped",
        "changes_only": changes["state_only"] if changes["requested"] else "skipped",
    }
    return Result(
        status="PASS" if ok else "FAIL",
        exit_code=EXIT_PASS if ok else EXIT_FAIL,
        mode=mode,
        message=message,
        problems=problems,
        events_count=len(entries),
        checks=checks,
        changes_only=changes,
        state_dir=str(state_dir),
        ledger=str(ledger),
    )


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)  # unknown flag -> argparse exit 2
    try:
        result = run(args)
    except UsageError as exc:
        result = Result(
            status="ERROR", exit_code=EXIT_USAGE, mode="shadow",
            message=f"argument error: {exc}", problems=[str(exc)],
            state_dir=str(args.state_dir), ledger=str(args.ledger),
        )
    except IOFailure as exc:
        result = Result(
            status="ERROR", exit_code=EXIT_IO, mode="shadow",
            message=f"IO error: {exc}", problems=[str(exc)],
            state_dir=str(args.state_dir), ledger=str(args.ledger),
        )

    if args.as_json:
        print(json.dumps(result.as_dict(), ensure_ascii=False, sort_keys=True))
    else:
        print(f"state_validate: {result.status} {result.message}")
        for problem in result.problems:
            print(f"  - {problem}")
        if result.changes_only["requested"]:
            print(
                f"  changes_only: state_only={result.changes_only['state_only']} "
                f"paths={result.changes_only['changed_paths']}"
            )
    return result.exit_code


if __name__ == "__main__":
    sys.exit(main())
