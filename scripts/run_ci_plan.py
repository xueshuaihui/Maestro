#!/usr/bin/env python3
"""Execute ci-plan.json step by step and record the real exit codes.

This is a *reproduction harness*, not a verdict: it lets the implementer and the
independent `client_operation_verifier` run the exact steps GitHub Actions would
run, on the exact working directories, and produce a machine-readable record.

It does NOT replace the independent real-client gate: an implementer running this
records `HARNESS_OBSERVED` at best. Only the verifier can turn it into PASS.

Usage:
    python3 scripts/run_ci_plan.py --plan <path/to/ci-plan.json>
    python3 scripts/run_ci_plan.py --plan <plan> --keep-going
    python3 scripts/run_ci_plan.py --plan <plan> --out evidence/ci-run.json
    python3 scripts/run_ci_plan.py --plan <plan> --keep-going --tested-commit <sha>

Note (2026-12-26, docs/00 §8): the historical default plan
`docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json` was archived with the rest of
docs/iterations/**. Pass --plan explicitly, or recover the archived plan with
`git show f932132b:docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json`.
"""
from __future__ import annotations

import argparse
import datetime as dt
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]  # <repo>
REPO = ROOT
DEFAULT_PLAN = ROOT / "docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json"  # archived 2026-12-26


def run_step(step: dict, keep_going: bool) -> bool:
    cwd = (REPO / step.get("working_directory", ".")).resolve()
    command = step["command"]
    started = dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds")
    completed = subprocess.run(command, shell=True, cwd=cwd, capture_output=True, text=True)
    tail = (completed.stdout or completed.stderr).strip().splitlines()[-6:]
    ok = completed.returncode == step.get("expected_exit", 0)
    print(f"[{'ok' if ok else 'FAIL'}] {step['category']} :: {command}")
    print(f"       cwd={cwd} exit={completed.returncode} expected={step.get('expected_exit', 0)} started={started}")
    for line in tail:
        print(f"       | {line}")
    if not ok and not keep_going:
        raise SystemExit(1)
    return ok


def git_output(*args: str) -> tuple[int, str]:
    probe = subprocess.run(
        ["git", "-C", str(REPO), *args], capture_output=True, text=True
    )
    return probe.returncode, probe.stdout.strip()


def worktree_state() -> dict[str, object]:
    """Describe the tree the steps actually run on.

    `git rev-parse HEAD` only says which commit was last made; it cannot tell
    "HEAD" from "HEAD plus uncommitted edits". Recording the porcelain status
    keeps a dirty run from being signed off as a clean commit (CR round 2, N-05).
    """
    code, status = git_output("status", "--porcelain")
    if code != 0:
        return {
            "worktree_clean": None,
            "dirty_paths": [],
            "worktree_describe": None,
            "worktree_status_source": "unavailable (not a git checkout)",
        }
    dirty_paths = [line for line in status.splitlines() if line.strip()]
    _, describe = git_output("describe", "--tags", "--always", "--dirty")
    return {
        "worktree_clean": not dirty_paths,
        "dirty_paths": dirty_paths[:20],
        "worktree_describe": describe or None,
        "worktree_status_source": "git status --porcelain",
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--keep-going", action="store_true")
    parser.add_argument("--out", default=None)
    parser.add_argument(
        "--plan",
        default=None,
        help="ci-plan.json to execute (default: the archived I1.1-001 plan, which no longer exists)",
    )
    parser.add_argument(
        "--tested-commit",
        default=None,
        help="commit SHA whose tree these results describe (recorded in the artifact)",
    )
    args = parser.parse_args()

    state = worktree_state()
    if state["worktree_clean"] is False:
        print("!" * 72)
        print("[WARN] worktree is NOT clean: the results below include uncommitted "
              "changes, yet the artifact still records a commit-ish tested_commit.")
        print(f"[WARN] {len(state['dirty_paths'])} dirty path(s) (first 20 shown in artifact):")
        for line in state["dirty_paths"]:
            print(f"[WARN]   {line}")
        print("!" * 72)

    if args.tested_commit is None:
        # A silent null makes the artifact untraceable to any tree (CR round 1, n-01).
        probe = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "HEAD"], capture_output=True, text=True
        )
        sha = probe.stdout.strip()
        if probe.returncode == 0 and sha:
            args.tested_commit = sha
            print(f"[info] --tested-commit omitted; recording git HEAD {sha[:12]}")
            if state["worktree_clean"] is False:
                print(
                    "[WARN] git HEAD was recorded but the worktree is dirty: "
                    "the 17 steps did NOT run on that commit alone."
                )
        else:
            print("[warn] --tested-commit omitted and git HEAD unreadable; artifact records null")

    plan_path = Path(args.plan) if args.plan else DEFAULT_PLAN
    if not plan_path.is_file():
        print(f"[error] ci-plan not found: {plan_path}")
        print("[error] the historical default plan was archived on 2026-12-26; "
              "pass --plan <path>, or recover it with "
              "'git show f932132b:docs/iterations/i1.1/TASK-I1.1-001/ci-plan.json'")
        return 2
    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    results = []
    failures = 0
    for step in plan["steps"]:
        try:
            ok = run_step(step, args.keep_going)
        except SystemExit:
            results.append({**step, "passed": False, "aborted": True})
            failures += 1
            break
        results.append({**step, "passed": ok})
        failures += 0 if ok else 1

    print(f"\nrun_ci_plan: {len(results) - failures}/{len(results)} steps matched expected_exit")

    if args.out:
        out = Path(args.out)
        if not out.is_absolute():
            out = (REPO / out).resolve()
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(
            json.dumps(
                {
                    "task_id": plan["task_id"],
                    "generated_from": str(PLAN.relative_to(REPO)),
                    "tested_commit": args.tested_commit,
                    "worktree_clean": state["worktree_clean"],
                    "dirty_paths": state["dirty_paths"],
                    "worktree_describe": state["worktree_describe"],
                    "worktree_status_source": state["worktree_status_source"],
                    "ran_at_utc": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
                    "host": sys.platform,
                    "note": "Implemented-by-implementer self-test. HARNESS_OBSERVED at best; "
                    "only an independent client_operation_verifier may judge PASS.",
                    "steps": results,
                },
                ensure_ascii=False,
                indent=2,
            )
            + "\n",
            encoding="utf-8",
        )
        print(f"wrote {out}")

    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
