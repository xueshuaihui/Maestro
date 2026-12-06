#!/usr/bin/env python3
"""Keep ci-plan.json, the CI workflow and the Cargo.lock digest in lockstep.

Three artefacts must never disagree:

  1. `.github/workflows/ci.yml` — what GitHub actually runs
  2. `iterations/i1.1/TASK-I1.1-001/ci-plan.json` — what the real-client
     verifier reads in the Harness UI and then reproduces by hand
  3. `iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256` — the digest of
     `src-tauri/Cargo.lock`

A step list that drifts from the workflow turns AC-02 into fiction: the
verifier would "confirm" checks that CI never runs. A stale digest turns the
lockfile claim into fiction the same way. This script is the only guard.

Silent-skip rules (order matters): the `continue-on-error` / `if: false` check
runs **before** the `setup:` exemption, so a verification step cannot dodge the
plan mirror by renaming itself `setup: …`. Only two exact setup step names are
exempt; anything else that starts with `setup:` fails.

Exit 0 when everything agrees, 1 with a precise diff otherwise. The
`workflow_steps()` helper takes a path so `tests/test_ci_plan_sync_guard.py`
can feed it hostile fixtures.
"""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT.parent / ".github/workflows/ci.yml"
PLAN = ROOT / "iterations/i1.1/TASK-I1.1-001/ci-plan.json"
DIGEST = ROOT / "iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256"
LOCK = ROOT / "src-tauri/Cargo.lock"

# Exact names of the runner-preparation steps. They install dependencies and
# are intentionally not reproduced by the verifier. Anything else that presents
# itself as `setup:` is treated as a hidden verification step and rejected.
SETUP_STEPS = frozenset(
    {
        "setup: front-end dependencies",
        "setup: python deps",
    }
)

FALSE_CONDITIONS = frozenset({"false", "${{false}}"})


def is_false_condition(value: object) -> bool:
    """Recognise `if: false`, `if: "false"` and `if: ${{ false }}`."""
    if value is False:
        return True
    if isinstance(value, str):
        return value.strip().lower().replace(" ", "") in FALSE_CONDITIONS
    return False


def workflow_steps(path: Path = WORKFLOW) -> list[dict[str, object]]:
    data = yaml.safe_load(path.read_text(encoding="utf-8"))
    steps: list[dict[str, object]] = []
    for job_name, job in data["jobs"].items():
        for step in job.get("steps", []):
            run = step.get("run")
            if run is None:
                continue
            name = str(step.get("name", ""))
            # Silent-skip detection comes first: a skippable step is never
            # allowed, not even when its name looks like a setup step.
            if step.get("continue-on-error") or is_false_condition(step.get("if")):
                raise SystemExit(
                    f"ci_plan_sync: FAIL job {job_name} step {name!r} has "
                    "continue-on-error/if:false — silent skips are not allowed"
                )
            if name.startswith("setup:"):
                if name not in SETUP_STEPS:
                    raise SystemExit(
                        f"ci_plan_sync: FAIL job {job_name} has setup step {name!r} "
                        "that is not in the exact-name allow-list "
                        f"{sorted(SETUP_STEPS)} — renaming a check to 'setup: …' "
                        "must not hide it from the plan"
                    )
                continue
            command = " ".join(run.strip().split())
            cwd = step.get("working-directory", ".") or "."
            steps.append({"category": job_name, "command": command, "working_directory": cwd})
    return steps


def main() -> int:
    problems: list[str] = []

    try:
        wf_steps = workflow_steps()
    except SystemExit as error:
        print(error)
        return 1

    plan = json.loads(PLAN.read_text(encoding="utf-8"))
    plan_steps = [
        {
            "category": step["category"],
            "command": " ".join(step["command"].strip().split()),
            "working_directory": step.get("working_directory", "."),
        }
        for step in plan["steps"]
    ]

    if wf_steps != plan_steps:
        problems.append("ci-plan.json does not mirror ci.yml")
        for index in range(max(len(wf_steps), len(plan_steps))):
            left = wf_steps[index] if index < len(wf_steps) else None
            right = plan_steps[index] if index < len(plan_steps) else None
            if left != right:
                problems.append(f"  step {index}: workflow={left} plan={right}")

    categories = [step["category"] for step in plan_steps]
    missing = {"toolchain", "rust", "node", "sql", "yaml_json", "doc_guards"} - set(categories)
    if missing:
        problems.append(f"ci-plan.json is missing required categories: {sorted(missing)}")

    for step in plan["steps"]:
        if not str(step.get("command", "")).strip():
            problems.append(f"empty command in category {step['category']}")
        if step.get("expected_exit") != 0:
            problems.append(f"category {step['category']} expects exit {step.get('expected_exit')}, not 0")

    if not LOCK.is_file():
        problems.append("src-tauri/Cargo.lock is missing — run cargo test/clippy once")
    else:
        digest_line = DIGEST.read_text(encoding="utf-8").strip() if DIGEST.is_file() else ""
        actual = hashlib.sha256(LOCK.read_bytes()).hexdigest()
        recorded = digest_line.split()[0] if digest_line else ""
        if recorded != actual:
            problems.append(f"cargo-lock.sha256 is stale: recorded={recorded or '<empty>'} actual={actual}")

    if problems:
        print("ci_plan_sync: FAIL")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"ci_plan_sync: PASS ({len(plan_steps)} steps mirror ci.yml, cargo.lock digest current)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
