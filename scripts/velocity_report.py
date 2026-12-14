#!/usr/bin/env python3
"""Generate the PROC-001 section 8 weekly metrics report (P-010).

Authority: docs/46_任务事务成本优化与快速推进方案.md (PROC-001 v1.2)
  * section 5  — scripts/velocity_report.py row ("从事件链与 git 计算度量看板")
  * section 8  — the eleven pinned metrics (nine core + two ledger extras)
  * section 9  — P-010 acceptance: "输出 §8 九项指标"

Data sources, all local and read-only:

* ``docs/tasks/state/<TASK-ID>/<NNNN>-<op>.json`` — claim/pcr/complete
  timestamps (the authoritative source once the EVENT period starts).
* ``git log`` / ``git branch -r --merged`` via subprocess (no network).
* ``docs/tasks/tasks.yaml`` — shadow-period fallback for completed tasks.
* ``evidence/gate.json`` — optional build-wait / review-round evidence.

Shadow period (``state/`` absent or empty) never crashes: metrics that need
event timestamps are reported as ``n/a (no events)`` while git-derived metrics
(PRs, rework commits, throughput, gaps, stale branches) still degrade from
git log + the task catalog. Exit codes: 0 success, 2 argument error, 3 IO/git
error. ``--dry-run`` and the default (no ``--out``) only print.
"""
from __future__ import annotations

import argparse
import json
import statistics
import subprocess
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any, NamedTuple

try:  # pragma: no cover - depends on environment
    import yaml
except ImportError:  # pragma: no cover - depends on environment
    yaml = None

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_STATE_DIR = ROOT / "docs" / "tasks" / "state"
DEFAULT_TASKS_YAML = ROOT / "docs" / "tasks" / "tasks.yaml"
DEFAULT_GATE = ROOT / "evidence" / "gate.json"
DEFAULT_DAYS = 7
GAP_HOURS = 2.0

NA = "n/a (no events)"

# PROC-001 §8 table order is significant: this is exactly the order printed in
# both the human table and the JSON list. Nine core metrics (rows 1-9) plus two
# ledger extras (rows 10-11) — the section says "复盘只看这十一个数".
METRIC_SPECS: tuple[tuple[str, str, str], ...] = (
    ("lead_time_p50", "lead time p50", "hours"),
    ("pr_per_task", "PR / 任务", "PR/task"),
    ("sub_sessions_per_task", "子会话 / 任务", "sessions/task"),
    ("review_rounds", "评审轮次", "rounds/task"),
    ("pcr_per_task", "PCR / 任务", "events/task"),
    ("rework_commits", "返工提交", "commits/task"),
    ("throughput", "吞吐", "tasks/day"),
    ("build_wait_ratio", "编译等待占比", "percent"),
    ("idle_gaps", "空档", "hours/gap"),
    ("stale_branches", "遗留分支", "branches"),
    ("main_red_light", "main 红灯", "minutes"),
)
CORE_METRIC_COUNT = 9

CLAIM_OPS = frozenset({"claim", "takeover"})
CLOSED_STATUSES = frozenset({"completed", "done"})

EXIT_OK = 0
EXIT_USAGE = 2
EXIT_IO = 3


class VelocityUsageError(Exception):
    """Bad arguments or date window (exit 2)."""


class VelocityIOError(Exception):
    """Filesystem or git failure (exit 3)."""


class Commit(NamedTuple):
    sha: str
    authored: datetime
    committed: datetime
    subject: str


# --------------------------------------------------------------------------- #
# time helpers
# --------------------------------------------------------------------------- #
def parse_timestamp(value: Any) -> datetime | None:
    """Parse an ISO-8601 timestamp into an aware UTC datetime (None if absent)."""
    if not isinstance(value, str) or not value.strip():
        return None
    text = value.strip().replace("Z", "+00:00")
    try:
        parsed = datetime.fromisoformat(text)
    except ValueError:
        return None
    if parsed.tzinfo is None:
        parsed = parsed.replace(tzinfo=timezone.utc)
    return parsed.astimezone(timezone.utc)


def parse_boundary(value: str, *, end: bool) -> datetime:
    """Parse --since/--until: YYYY-MM-DD or full ISO-8601, naive values are UTC."""
    text = value.strip()
    if not text:
        raise VelocityUsageError("empty date bound")
    # A plain calendar date covers the whole day.
    if len(text) == 10 and text[4] == "-" and text[7] == "-":
        try:
            day = datetime.strptime(text, "%Y-%m-%d").replace(tzinfo=timezone.utc)
        except ValueError as exc:
            raise VelocityUsageError(f"invalid date {value!r}: {exc}") from exc
        return day + (timedelta(days=1) - timedelta(microseconds=1) if end else timedelta(0))
    parsed = parse_timestamp(text)
    if parsed is None:
        raise VelocityUsageError(f"invalid date {value!r}: expected YYYY-MM-DD or ISO-8601")
    return parsed


def resolve_window(args: argparse.Namespace) -> tuple[datetime, datetime, str]:
    if args.week and (args.since or args.until):
        raise VelocityUsageError("--week cannot be combined with --since/--until")
    if args.week or (not args.since and not args.until):
        until = datetime.now(timezone.utc)
        since = until - timedelta(days=DEFAULT_DAYS)
        return since, until, "week"
    preset = "custom"
    if args.since and args.until:
        since = parse_boundary(args.since, end=False)
        until = parse_boundary(args.until, end=True)
    elif args.since:
        since = parse_boundary(args.since, end=False)
        until = datetime.now(timezone.utc)
    else:
        until = parse_boundary(args.until, end=True)
        since = until - timedelta(days=DEFAULT_DAYS)
    if since >= until:
        raise VelocityUsageError("--since must be earlier than --until")
    return since, until, preset


def in_window(ts: datetime | None, since: datetime, until: datetime) -> bool:
    return ts is not None and since <= ts <= until


def rounded(value: float, digits: int = 2) -> float:
    return round(float(value), digits)


# --------------------------------------------------------------------------- #
# git (read-only)
# --------------------------------------------------------------------------- #
def git(args: list[str], root: Path) -> str:
    try:
        result = subprocess.run(
            ["git", "-C", str(root), *args],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=60,
            check=False,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        raise VelocityIOError(f"git {' '.join(args)} failed: {exc}") from exc
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip()
        raise VelocityIOError(f"git {' '.join(args)} failed ({result.returncode}): {detail}")
    return result.stdout.decode("utf-8", "replace")


def load_commits(root: Path, since: datetime, until: datetime) -> list[Commit]:
    """Read commits in the window; git filters on committer date."""
    fmt = "%H%x1f%aI%x1f%cI%x1f%s%x1e"
    raw = git(
        [
            "log",
            f"--since={since.isoformat()}",
            f"--until={until.isoformat()}",
            f"--pretty=format:{fmt}",
        ],
        root,
    )
    commits: list[Commit] = []
    for record in raw.split("\x1e"):
        record = record.strip("\n")
        if not record.strip():
            continue
        fields = record.split("\x1f")
        if len(fields) < 4:
            continue
        authored = parse_timestamp(fields[1])
        committed = parse_timestamp(fields[2])
        if authored is None or committed is None:
            continue
        commits.append(Commit(fields[0], authored, committed, fields[3]))
    return commits


def count_stale_branches(root: Path) -> int:
    """Remote branches already merged into HEAD (excluding the default branch)."""
    raw = git(["branch", "-r", "--merged", "HEAD"], root)
    count = 0
    for line in raw.splitlines():
        name = line.strip()
        if not name or "->" in name or name.startswith("origin/HEAD"):
            continue
        if name.rsplit("/", 1)[-1] in {"main", "master"}:
            continue
        count += 1
    return count


# --------------------------------------------------------------------------- #
# local files (event chain / catalog / optional gate evidence)
# --------------------------------------------------------------------------- #
def load_events(state_dir: Path) -> dict[str, list[dict[str, Any]]]:
    """Load every ``<TASK-ID>/<NNNN>-<op>.json`` event, grouped by task."""
    if not state_dir.exists():
        return {}
    if not state_dir.is_dir():
        raise VelocityIOError(f"state path is not a directory: {state_dir}")
    grouped: dict[str, list[dict[str, Any]]] = {}
    for task_dir in sorted(
        p for p in state_dir.iterdir()
        if p.is_dir() and p.name.startswith("TASK-")
    ):
        for path in sorted(task_dir.glob("*.json")):
            try:
                event = json.loads(path.read_text(encoding="utf-8"))
            except OSError as exc:
                raise VelocityIOError(f"cannot read event file {path}: {exc}") from exc
            except json.JSONDecodeError as exc:
                raise VelocityIOError(f"event file {path} is not valid JSON: {exc}") from exc
            if not isinstance(event, dict):
                raise VelocityIOError(f"event file {path} does not contain a JSON object")
            enriched = dict(event)
            enriched["_task_id"] = event.get("task_id", task_dir.name)
            enriched["_op"] = event.get("op", "")
            grouped.setdefault(task_dir.name, []).append(enriched)
    return grouped


def event_time(event: dict[str, Any], *, complete: bool = False) -> datetime | None:
    if complete:
        return parse_timestamp(event.get("completed_at_utc")) or parse_timestamp(
            event.get("claimed_at_utc")
        )
    return parse_timestamp(event.get("claimed_at_utc"))


def load_task_statuses(path: Path) -> dict[str, str]:
    """Read task_id -> status from tasks.yaml; tolerant of missing PyYAML/file."""
    if not path.is_file():
        return {}
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise VelocityIOError(f"cannot read tasks.yaml {path}: {exc}") from exc
    statuses: dict[str, str] = {}
    if yaml is not None:
        try:
            data = yaml.safe_load(text)
        except Exception as exc:  # yaml.YAMLError subclasses vary by version
            raise VelocityIOError(f"tasks.yaml {path} is not valid YAML: {exc}") from exc
        if isinstance(data, dict) and isinstance(data.get("tasks"), list):
            for task in data["tasks"]:
                if isinstance(task, dict) and isinstance(task.get("task_id"), str):
                    statuses[task["task_id"]] = str(task.get("status", ""))
            return statuses
    # Minimal fallback for a missing PyYAML: scan adjacent task_id/status lines.
    task_id: str | None = None
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("task_id:"):
            task_id = stripped.split(":", 1)[1].strip().strip("\"'")
        elif stripped.startswith("status:") and task_id:
            statuses[task_id] = stripped.split(":", 1)[1].strip().strip("\"'")
            task_id = None
    return statuses


def load_gate(path: Path) -> dict[str, Any] | None:
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except OSError as exc:
        raise VelocityIOError(f"cannot read gate file {path}: {exc}") from exc
    except json.JSONDecodeError as exc:
        raise VelocityIOError(f"gate file {path} is not valid JSON: {exc}") from exc
    return data if isinstance(data, dict) else None


# --------------------------------------------------------------------------- #
# metric computation
# --------------------------------------------------------------------------- #
def compute_metrics(
    *,
    events: dict[str, list[dict[str, Any]]],
    commits: list[Commit],
    statuses: dict[str, str],
    gate: dict[str, Any] | None,
    since: datetime,
    until: datetime,
    stale_branches: int,
) -> list[dict[str, Any]]:
    """Compute the eleven §8 metrics as name/value/unit/source records."""
    has_events = any(
        in_window(event_time(event), since, until)
        or in_window(event_time(event, complete=True), since, until)
        for chain in events.values()
        for event in chain
    )

    # Per-task event summaries, restricted to the reporting window.
    leads: list[float] = []
    pcr_count = 0
    review_rounds: list[float] = []
    session_counts: list[int] = []
    completed_from_events = 0
    for chain in events.values():
        claims = [
            event_time(event)
            for event in chain
            if event.get("_op") in CLAIM_OPS and in_window(event_time(event), since, until)
        ]
        completes = [
            event
            for event in chain
            if event.get("_op") == "complete"
            and in_window(event_time(event, complete=True), since, until)
        ]
        if completes:
            completed_from_events += 1
            claimed_at = min(claims) if claims else None
            finished_at = min(
                ts for ts in (event_time(e, complete=True) for e in completes) if ts is not None
            )
            if claimed_at is not None and finished_at >= claimed_at:
                leads.append((finished_at - claimed_at).total_seconds() / 3600.0)
            # Review rounds: explicit event field wins, gate.json is fallback.
            rounds = next(
                (
                    float(e["review_rounds"])
                    for e in completes
                    if isinstance(e.get("review_rounds"), (int, float))
                    and not isinstance(e.get("review_rounds"), bool)
                ),
                None,
            )
            if rounds is None and gate is not None:
                gate_rounds = [
                    float(g["round"])
                    for g in (gate.get("gates") or [])
                    if isinstance(g, dict)
                    and g.get("method") == "code_review"
                    and isinstance(g.get("round"), (int, float))
                ]
                if gate_rounds:
                    rounds = max(gate_rounds)
            if rounds is not None:
                review_rounds.append(rounds)
        sessions = {
            str(event["session"])
            for event in chain
            if isinstance(event.get("session"), str) and event["session"]
        }
        if sessions:
            session_counts.append(len(sessions))

    pcr_count = sum(
        1
        for chain in events.values()
        for event in chain
        if event.get("_op") == "pcr" and in_window(event_time(event), since, until)
    )

    completed = completed_from_events if has_events else sum(
        1 for status in statuses.values() if status in CLOSED_STATUSES
    )
    merged_prs = sum(
        1
        for commit in commits
        if commit.subject.lower().startswith("merge pull request #")
    )
    rework = sum(1 for commit in commits if commit.subject.lower().startswith("fix"))

    days = max(1.0, (until - since).total_seconds() / 86400.0)

    # Gaps > 2h between consecutive commits in the reporting window.
    timestamps = sorted(commit.committed for commit in commits)
    gaps = [
        rounded((later - earlier).total_seconds() / 3600.0, 1)
        for earlier, later in zip(timestamps, timestamps[1:])
        if (later - earlier).total_seconds() > GAP_HOURS * 3600
    ]

    build_wait = NA
    main_red = NA
    if gate is not None:
        wait = gate.get("build_wait_minutes")
        total = gate.get("total_work_minutes")
        if (
            isinstance(wait, (int, float))
            and isinstance(total, (int, float))
            and total > 0
        ):
            build_wait = rounded(100.0 * float(wait) / float(total), 1)
        red = gate.get("main_red_light_minutes")
        if isinstance(red, (int, float)) and not isinstance(red, bool):
            main_red = rounded(float(red), 1)

    def ratio(numerator: int | float, *, denominator: int) -> Any:
        if denominator <= 0:
            return NA
        return rounded(numerator / denominator)  # type: ignore[operator]

    values: dict[str, Any] = {
        "lead_time_p50": rounded(statistics.median(leads)) if leads else NA,
        "pr_per_task": ratio(merged_prs, denominator=completed),
        "sub_sessions_per_task": (
            rounded(sum(session_counts) / completed)
            if session_counts and completed > 0
            else NA
        ),
        "review_rounds": (
            rounded(statistics.mean(review_rounds))
            if review_rounds and completed > 0
            else NA
        ),
        "pcr_per_task": ratio(pcr_count, denominator=completed),
        "rework_commits": ratio(rework, denominator=completed),
        "throughput": (
            rounded(completed / days)
            if (has_events or statuses) and completed > 0
            else NA
        ),
        "build_wait_ratio": build_wait,
        "idle_gaps": gaps if gaps else NA,
        "stale_branches": stale_branches,
        "main_red_light": main_red,
    }
    sources: dict[str, str] = {
        "lead_time_p50": "events:claim/complete",
        "pr_per_task": "git log + events/tasks.yaml",
        "sub_sessions_per_task": "events/gate.json",
        "review_rounds": "events/gate.json",
        "pcr_per_task": "events:pcr",
        "rework_commits": "git log + events/tasks.yaml",
        "throughput": "events + git window",
        "build_wait_ratio": "evidence/gate.json",
        "idle_gaps": "git log",
        "stale_branches": "git branch -r --merged",
        "main_red_light": "evidence/gate.json",
    }
    return [
        {
            "key": key,
            "name": name,
            "value": values[key],
            "unit": unit,
            "source": sources[key],
        }
        for key, name, unit in METRIC_SPECS
    ]


# --------------------------------------------------------------------------- #
# rendering
# --------------------------------------------------------------------------- #
def build_report(metrics: list[dict[str, Any]], since: datetime, until: datetime, preset: str) -> dict[str, Any]:
    return {
        "schema_version": 1,
        "window": {
            "preset": preset,
            "since": since.isoformat(),
            "until": until.isoformat(),
        },
        "metrics": metrics,
    }


def render_json(report: dict[str, Any]) -> str:
    return json.dumps(report, ensure_ascii=False, indent=2) + "\n"


def render_text(report: dict[str, Any]) -> str:
    window = report["window"]
    lines = [
        "velocity_report: PROC-001 §8 metrics "
        f"(preset={window['preset']} since={window['since']} until={window['until']})",
        f"{'metric':<24} {'value':<28} {'unit':<14} source",
        "-" * 88,
    ]
    for item in report["metrics"]:
        value = item["value"]
        rendered = ", ".join(str(v) for v in value) if isinstance(value, list) else str(value)
        lines.append(
            f"{item['name']:<24} {rendered:<28} {item['unit']:<14} {item['source']}"
        )
    lines.append(f"({len(METRIC_SPECS)} metrics; first {CORE_METRIC_COUNT} are §8 core)")
    return "\n".join(lines) + "\n"


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Generate the PROC-001 §8 weekly velocity report (local-only, read-only)."
    )
    parser.add_argument("--week", action="store_true", help="last 7 days (default when no bound is given)")
    parser.add_argument("--since", help="window start: YYYY-MM-DD or ISO-8601 (UTC when naive)")
    parser.add_argument("--until", help="window end: YYYY-MM-DD (whole day) or ISO-8601")
    parser.add_argument(
        "--state-dir", default=str(DEFAULT_STATE_DIR),
        help="event root (default: docs/tasks/state)",
    )
    parser.add_argument("--out", help="write the report to this path instead of stdout")
    parser.add_argument("--json", action="store_true", help="emit structured JSON")
    parser.add_argument("--dry-run", action="store_true", help="print only; never write --out")
    parser.add_argument(
        "--repo-root", default=str(ROOT),
        help="repository for git log/branch queries (default: this repo)",
    )
    parser.add_argument(
        "--tasks-yaml", default=None,
        help="shadow-period task catalog (default: <repo-root>/docs/tasks/tasks.yaml)",
    )
    parser.add_argument(
        "--gate", default=None,
        help="optional evidence/gate.json (default: <repo-root>/evidence/gate.json)",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        since, until, preset = resolve_window(args)
        repo_root = Path(args.repo_root)
        state_dir = Path(args.state_dir)
        tasks_yaml = Path(args.tasks_yaml) if args.tasks_yaml else repo_root / "docs" / "tasks" / "tasks.yaml"
        gate_path = Path(args.gate) if args.gate else repo_root / "evidence" / "gate.json"

        events = load_events(state_dir)
        commits = load_commits(repo_root, since, until)
        statuses = load_task_statuses(tasks_yaml)
        gate = load_gate(gate_path)
        stale = count_stale_branches(repo_root)
        metrics = compute_metrics(
            events=events,
            commits=commits,
            statuses=statuses,
            gate=gate,
            since=since,
            until=until,
            stale_branches=stale,
        )
        report = build_report(metrics, since, until, preset)
        text = render_json(report) if args.json else render_text(report)

        if args.out and not args.dry_run:
            out = Path(args.out)
            try:
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_text(text, encoding="utf-8")
            except OSError as exc:
                raise VelocityIOError(f"cannot write report {out}: {exc}") from exc
            print(f"wrote {out}", file=sys.stderr)
        else:
            sys.stdout.write(text)
        return EXIT_OK
    except VelocityUsageError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_USAGE
    except VelocityIOError as exc:
        print(f"IO ERROR: {exc}", file=sys.stderr)
        return EXIT_IO


if __name__ == "__main__":
    sys.exit(main())
