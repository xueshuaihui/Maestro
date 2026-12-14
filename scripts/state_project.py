#!/usr/bin/env python3
"""Project PROC-001 task state events into ``tasks.yaml`` and guard consistency (P-002).

Authority: docs/46_任务事务成本优化与快速推进方案.md (PROC-001 v1.2)
  * section 3.1 (T1)  — tasks.yaml becomes a generated projection view
  * section 5         — scripts/state_project.py row
  * section 9         — P-002 acceptance: 132 tasks, semantic equivalence

Two modes:

* Shadow period (default, ``--check`` only): ``docs/tasks/state/`` is empty and
  ``docs/tasks/tasks.yaml`` is still authoritative. ``--check`` is a semantic
  guard over the 132-task catalog (unique IDs, legal status vocabulary, legal
  claim/completion objects, resolvable dependencies). It never writes.
* EVENT period (``--events-required``): events are aggregated per task and
  replayed (claim / pcr / takeover / release / complete) to derive status,
  claim and completion. Non-check projection writes a YAML view prefixed with
  ``# GENERATED — do not edit``; ``--check`` compares the replayed view with
  the on-disk catalog *after parsing* (key order and comments are irrelevant).

PyYAML is used when available (it is already an environment dependency of
scripts/state_append.py); no dependency files are added. Exit codes:
  0 consistent / valid, 1 inconsistent, 2 argument or precondition error,
  3 filesystem IO error. ``--check`` and ``--dry-run`` never write.
"""
from __future__ import annotations

import argparse
import copy
import json
import re
import sys
from pathlib import Path
from typing import Any

try:  # pragma: no cover - depends on environment
    import yaml
except ImportError:  # pragma: no cover - depends on environment
    yaml = None

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUTPUT = ROOT / "docs" / "tasks" / "tasks.yaml"
DEFAULT_STATE_DIR = ROOT / "docs" / "tasks" / "state"
DEFAULT_CARDS_DIR = ROOT / "docs" / "tasks" / "cards"

GENERATED_HEADER = (
    "# GENERATED — do not edit\n"
    "# Produced by scripts/state_project.py from task cards + docs/tasks/state/ events.\n"
)
EXPECTED_TASK_COUNT = 132

# Contract vocabulary from tests/test_task_readiness.py and DOC-045 D-9
# (``done`` is the legacy alias of ``completed``).
ACTIVE_STATUSES = frozenset({"claimed", "in_progress", "blocked"})
CLOSED_STATUSES = frozenset({"completed", "done"})
OPEN_STATUSES = frozenset({"ready", "ready_for_refinement", "unassigned"})
VALID_STATUSES = ACTIVE_STATUSES | CLOSED_STATUSES | OPEN_STATUSES

OPS = ("claim", "pcr", "complete", "release", "takeover")
CLAIM_OPS = ("claim", "takeover")
COMPLETE_FIELDS = ("merge_commit_sha", "verified_head_sha", "gate_ref")
EVENT_FILE_RE = re.compile(r"^(\d{4})-([a-z]+)\.json$")
CARD_STATUS_RE = re.compile(r"^\|\s*状态\s*\|\s*([^|]+)\|", re.MULTILINE)

EXIT_OK = 0
EXIT_MISMATCH = 1
EXIT_USAGE = 2
EXIT_IO = 3


class ProjectionError(Exception):
    """Base class for deterministic, reported failures."""


class SemanticError(ProjectionError):
    """Invalid catalog / event data or a projection mismatch (exit 1)."""


class UsageError(ProjectionError):
    """Bad arguments or an unmet phase precondition (exit 2)."""


class ProjectionIOError(ProjectionError):
    """Filesystem or YAML decoding failure (exit 3)."""


# --------------------------------------------------------------------------- #
# YAML / file helpers
# --------------------------------------------------------------------------- #
def _require_yaml() -> None:
    if yaml is None:
        raise UsageError(
            "PyYAML is not installed in this Python environment; install it in "
            "the environment (do NOT add a dependency file to the repo) before "
            "running scripts/state_project.py"
        )


def load_catalog(path: Path) -> dict[str, Any]:
    """Parse tasks.yaml into a dict; comments and key order are not significant."""
    _require_yaml()
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise ProjectionIOError(f"cannot read tasks.yaml {path}: {exc}") from exc
    try:
        data = yaml.safe_load(text)
    except yaml.YAMLError as exc:
        raise ProjectionIOError(f"tasks.yaml {path} is not valid YAML: {exc}") from exc
    if not isinstance(data, dict) or not isinstance(data.get("tasks"), list):
        raise SemanticError(f"tasks.yaml {path} has no 'tasks' list")
    return data


def render_yaml(catalog: dict[str, Any]) -> str:
    _require_yaml()
    try:
        body = yaml.safe_dump(
            catalog, allow_unicode=True, sort_keys=False,
            default_flow_style=False, width=4096,
        )
    except yaml.YAMLError as exc:
        raise ProjectionIOError(f"cannot serialize projection: {exc}") from exc
    return GENERATED_HEADER + body


def write_output(path: Path, text: str, dry_run: bool) -> None:
    if dry_run:
        sys.stdout.write(text)
        return
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    except OSError as exc:
        raise ProjectionIOError(f"cannot write projection {path}: {exc}") from exc
    print(f"wrote {path}")


# --------------------------------------------------------------------------- #
# shadow-period semantic guard
# --------------------------------------------------------------------------- #
def _nonempty_str(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


def _valid_claim(claim: Any) -> bool:
    return (
        isinstance(claim, dict)
        and _nonempty_str(claim.get("claim_id"))
        and isinstance(claim.get("claim_epoch"), int)
        and not isinstance(claim.get("claim_epoch"), bool)
        and int(claim["claim_epoch"]) >= 1
        and _nonempty_str(claim.get("owner_machine"))
    )


def _valid_completion(completion: Any) -> bool:
    return (
        isinstance(completion, dict)
        and _nonempty_str(completion.get("merge_commit_sha"))
        and _nonempty_str(completion.get("verified_head_sha"))
    )


def validate_shadow_catalog(catalog: dict[str, Any]) -> list[str]:
    """Return all semantic problems of the authoritative 132-task catalog."""
    problems: list[str] = []
    tasks = catalog.get("tasks")
    if not isinstance(tasks, list):
        return ["catalog has no 'tasks' list"]
    if len(tasks) != EXPECTED_TASK_COUNT:
        problems.append(
            f"expected {EXPECTED_TASK_COUNT} tasks, found {len(tasks)}"
        )

    seen: set[str] = set()
    ids: set[str] = set()
    for index, task in enumerate(tasks):
        label = f"tasks[{index}]"
        if not isinstance(task, dict):
            problems.append(f"{label}: not a mapping")
            continue
        task_id = task.get("task_id")
        if not _nonempty_str(task_id):
            problems.append(f"{label}: missing task_id")
            continue
        label = str(task_id)
        if task_id in seen:
            problems.append(f"{label}: duplicate task_id")
        seen.add(task_id)
        ids.add(task_id)

        status = task.get("status")
        if not isinstance(status, str) or status not in VALID_STATUSES:
            problems.append(f"{label}: illegal status {status!r}")

        claim = task.get("claim")
        completion = task.get("completion")
        if status in ACTIVE_STATUSES | CLOSED_STATUSES:
            if not _valid_claim(claim):
                problems.append(f"{label}: status {status!r} needs a legal claim object")
        elif claim not in (None, {}):
            problems.append(f"{label}: status {status!r} must not carry a claim object")

        if status in CLOSED_STATUSES:
            if not _valid_completion(completion):
                problems.append(f"{label}: status {status!r} needs a legal completion object")
        elif completion not in (None, {}):
            problems.append(f"{label}: status {status!r} must not carry a completion object")

        deps = task.get("depends_on", [])
        if deps is None:
            deps = []
        if not isinstance(deps, list):
            problems.append(f"{label}: depends_on must be a list of task IDs")
            continue
        for dep in deps:
            if not _nonempty_str(dep):
                problems.append(f"{label}: empty dependency reference")
            elif dep == task_id:
                problems.append(f"{label}: self-dependency {dep}")
    # Resolve dependency references only after all task IDs are known.
    for task in tasks:
        if not isinstance(task, dict) or not _nonempty_str(task.get("task_id")):
            continue
        deps = task.get("depends_on") or []
        if not isinstance(deps, list):
            continue
        for dep in deps:
            if isinstance(dep, str) and _nonempty_str(dep) and dep not in ids:
                problems.append(f"{task['task_id']}: unknown dependency {dep!r}")
    return problems


# --------------------------------------------------------------------------- #
# EVENT-period replay
# --------------------------------------------------------------------------- #
def read_events(state_dir: Path, task_id: str) -> list[dict[str, Any]]:
    """Read and minimally validate one task's ordered event chain."""
    task_dir = state_dir / task_id
    if not task_dir.exists():
        return []
    if not task_dir.is_dir():
        raise ProjectionIOError(f"state path is not a directory: {task_dir}")
    events: list[dict[str, Any]] = []
    for path in sorted(task_dir.glob("*.json")):
        match = EVENT_FILE_RE.match(path.name)
        if not match:
            raise SemanticError(f"{task_id}: unexpected event file name {path.name}")
        try:
            event = json.loads(path.read_text(encoding="utf-8"))
        except OSError as exc:
            raise ProjectionIOError(f"cannot read event file {path}: {exc}") from exc
        except json.JSONDecodeError as exc:
            raise ProjectionIOError(f"event file {path} is not valid JSON: {exc}") from exc
        if not isinstance(event, dict):
            raise SemanticError(f"{task_id}: {path.name} does not contain a JSON object")
        if event.get("op") not in OPS:
            raise SemanticError(f"{task_id}: {path.name} has illegal op {event.get('op')!r}")
        if event.get("task_id") != task_id:
            raise SemanticError(
                f"{task_id}: {path.name} task_id is {event.get('task_id')!r}"
            )
        seq = event.get("seq")
        if not isinstance(seq, int) or isinstance(seq, bool) or seq < 1:
            raise SemanticError(f"{task_id}: {path.name} has illegal seq {seq!r}")
        if int(match.group(1)) != seq:
            raise SemanticError(f"{task_id}: {path.name} seq disagrees with file name")
        for field in ("claim_id", "owner_machine"):
            if not _nonempty_str(event.get(field)):
                raise SemanticError(f"{task_id}: {path.name} needs {field}")
        epoch = event.get("claim_epoch")
        if not isinstance(epoch, int) or isinstance(epoch, bool) or epoch < 1:
            raise SemanticError(f"{task_id}: {path.name} needs claim_epoch >= 1")
        if event.get("op") == "complete":
            for field in COMPLETE_FIELDS:
                if not _nonempty_str(event.get(field)):
                    raise SemanticError(f"{task_id}: {path.name} needs {field}")
        events.append(event)

    seqs = [event["seq"] for event in events]
    if seqs != list(range(1, len(events) + 1)):
        raise SemanticError(f"{task_id}: event chain has gaps or duplicates: {seqs}")
    if events and events[0]["op"] != "claim":
        raise SemanticError(f"{task_id}: first event must be claim, got {events[0]['op']!r}")
    epochs = [
        event["claim_epoch"] for event in events if event["op"] in CLAIM_OPS
    ]
    if epochs != sorted(set(epochs)):
        raise SemanticError(f"{task_id}: claim_epoch must strictly increase: {epochs}")
    return events


def card_statuses(cards_dir: Path) -> dict[str, str]:
    """Read the ``| 状态 |`` mirror row from each task card, when present."""
    if not cards_dir.exists():
        return {}
    if not cards_dir.is_dir():
        raise ProjectionIOError(f"cards path is not a directory: {cards_dir}")
    found: dict[str, str] = {}
    for path in sorted(cards_dir.glob("TASK-*.md")):
        try:
            text = path.read_text(encoding="utf-8")
        except OSError as exc:
            raise ProjectionIOError(f"cannot read card {path}: {exc}") from exc
        match = CARD_STATUS_RE.search(text)
        if match:
            found[path.stem] = match.group(1).strip()
    return found


def replay_task(events: list[dict[str, Any]]) -> tuple[str, dict[str, Any] | None, dict[str, Any] | None]:
    """Fold an ordered event chain into (status, claim, completion)."""
    status = "ready"
    claim: dict[str, Any] | None = None
    completion: dict[str, Any] | None = None
    for event in events:
        op = event["op"]
        if op in CLAIM_OPS:
            claim = {
                "claim_id": event["claim_id"],
                "claim_epoch": event["claim_epoch"],
                "owner_machine": event["owner_machine"],
                "claimed_at_utc": event.get("claimed_at_utc", ""),
            }
            for field in ("worktree_id", "base_sha", "task_spec_sha256"):
                if field in event:
                    claim[field] = event[field]
            status = "claimed"
            completion = None
        elif op == "pcr":
            continue  # plan revision only; lifecycle state is unchanged
        elif op == "release":
            if claim is None:
                raise SemanticError(
                    f"{event['task_id']}: release without an active claim"
                )
            claim = None
            completion = None
            status = "ready"
        elif op == "complete":
            if claim is None:
                raise SemanticError(
                    f"{event['task_id']}: complete without an active claim"
                )
            completion = {
                "merge_commit_sha": event["merge_commit_sha"],
                "verified_head_sha": event["verified_head_sha"],
                "gate_ref": event["gate_ref"],
                "completed_at_utc": event.get("claimed_at_utc", ""),
            }
            status = "completed"
    return status, claim, completion


def build_projection(
    catalog: dict[str, Any], state_dir: Path, cards_dir: Path
) -> dict[str, Any]:
    """Rebuild state fields from events; keep other catalog fields untouched."""
    projected = copy.deepcopy(catalog)
    cards = card_statuses(cards_dir)
    for task in projected["tasks"]:
        if not isinstance(task, dict) or not _nonempty_str(task.get("task_id")):
            raise SemanticError("catalog contains a task without a legal task_id")
        task_id = str(task["task_id"])
        events = read_events(state_dir, task_id)
        if not events:
            # Migration fallback: tasks without events keep their last
            # projected state; the card status row is only a mirror.
            if task_id in cards and cards[task_id] in VALID_STATUSES:
                task["status"] = cards[task_id]
            continue
        status, claim, completion = replay_task(events)
        task["status"] = status
        if claim is None:
            task.pop("claim", None)
        else:
            task["claim"] = claim
        if completion is None:
            task.pop("completion", None)
        else:
            task["completion"] = completion
    return projected


def diff_catalogs(expected: dict[str, Any], actual: dict[str, Any]) -> list[str]:
    """Semantic diff of two parsed catalogs (key order / comments ignored)."""
    problems: list[str] = []
    for key in sorted(set(expected) | set(actual)):
        if key == "tasks":
            continue
        if expected.get(key, "<MISSING>") != actual.get(key, "<MISSING>"):
            problems.append(f"top-level {key}: {expected.get(key)!r} != {actual.get(key)!r}")
    expected_tasks = expected.get("tasks") or []
    actual_tasks = actual.get("tasks") or []
    if not isinstance(expected_tasks, list) or not isinstance(actual_tasks, list):
        return problems + ["tasks is not a list"]
    left = {
        t["task_id"]: t for t in expected_tasks
        if isinstance(t, dict) and _nonempty_str(t.get("task_id"))
    }
    right = {
        t["task_id"]: t for t in actual_tasks
        if isinstance(t, dict) and _nonempty_str(t.get("task_id"))
    }
    if len(left) != len(expected_tasks) or len(right) != len(actual_tasks):
        problems.append("catalog has duplicate or missing task_id entries")
    for task_id in sorted(set(left) | set(right)):
        if task_id not in left or task_id not in right:
            problems.append(f"{task_id}: missing from one side")
            continue
        for field in sorted(set(left[task_id]) | set(right[task_id])):
            if left[task_id].get(field, "<MISSING>") != right[task_id].get(field, "<MISSING>"):
                problems.append(
                    f"{task_id}.{field}: "
                    f"{left[task_id].get(field)!r} != {right[task_id].get(field)!r}"
                )
    return problems


def has_any_event(state_dir: Path) -> bool:
    if not state_dir.exists():
        return False
    if not state_dir.is_dir():
        raise ProjectionIOError(f"state path is not a directory: {state_dir}")
    return any(state_dir.glob("TASK-*/*.json"))


def print_result(ok: bool, message: str, problems: list[str] | None = None) -> None:
    outcome = "PASS" if ok else "FAIL"
    print(f"state_project: {outcome} {message}")
    for problem in problems or []:
        print(f"  - {problem}")


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Project PROC-001 state events into tasks.yaml, or guard its consistency."
    )
    parser.add_argument(
        "--check", action="store_true",
        help="read-only consistency guard (shadow semantic check by default)",
    )
    parser.add_argument(
        "--output", default=str(DEFAULT_OUTPUT),
        help="tasks.yaml projection path / check source (default: docs/tasks/tasks.yaml)",
    )
    parser.add_argument(
        "--state-dir", default=str(DEFAULT_STATE_DIR),
        help="event root (default: docs/tasks/state)",
    )
    parser.add_argument(
        "--cards-dir", default=str(DEFAULT_CARDS_DIR),
        help="task cards root (default: docs/tasks/cards)",
    )
    parser.add_argument(
        "--events-required", action="store_true",
        help="require and replay the event chain (EVENT period); otherwise shadow mode",
    )
    parser.add_argument(
        "--dry-run", action="store_true",
        help="print the projection instead of writing it; --check is always read-only",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    output = Path(args.output)
    state_dir = Path(args.state_dir)
    cards_dir = Path(args.cards_dir)
    try:
        if args.check:
            catalog = load_catalog(output)
            if args.events_required:
                if not has_any_event(state_dir):
                    raise UsageError(
                        "EVENT period is not ready: no events under "
                        f"{state_dir}; use plain --check for the shadow-period guard"
                    )
                projected = build_projection(catalog, state_dir, cards_dir)
                problems = diff_catalogs(projected, catalog)
                print_result(
                    not problems,
                    f"event projection vs {output}: tasks={len(catalog['tasks'])}",
                    problems,
                )
                return EXIT_OK if not problems else EXIT_MISMATCH
            problems = validate_shadow_catalog(catalog)
            print_result(
                not problems,
                f"shadow semantic guard on {output}: tasks={len(catalog['tasks'])}",
                problems,
            )
            return EXIT_OK if not problems else EXIT_MISMATCH

        if not args.events_required:
            raise UsageError(
                "shadow period: tasks.yaml is authoritative; refusing to write a "
                f"projection to {output} without --events-required (use --check)"
            )
        # Re-project in place when --output already exists; otherwise use the
        # canonical tasks.yaml as the attribute source and write a fresh view.
        source = output if output.exists() else DEFAULT_OUTPUT
        catalog = load_catalog(source)
        projected = build_projection(catalog, state_dir, cards_dir)
        write_output(output, render_yaml(projected), args.dry_run)
        if args.dry_run:
            print(
                f"state_project: PASS dry-run projection: tasks={len(projected['tasks'])}",
                file=sys.stderr,
            )
        return EXIT_OK
    except SemanticError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_MISMATCH
    except UsageError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_USAGE
    except ProjectionIOError as exc:
        print(f"IO ERROR: {exc}", file=sys.stderr)
        return EXIT_IO


if __name__ == "__main__":
    sys.exit(main())
