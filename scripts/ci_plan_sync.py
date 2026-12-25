#!/usr/bin/env python3
"""Keep ci-plan.json, the CI workflow and the Cargo.lock digest in lockstep.

Three artefacts must never disagree:

  1. `.github/workflows/ci.yml` — what GitHub actually runs
  2. `docs/tasks/ci/ci-plan.json` — what the real-client
     verifier reads in the Harness UI and then reproduces by hand
  3. `docs/iterations/i1.1/TASK-I1.1-001/cargo-lock.sha256` — the digest of
     `src-tauri/Cargo.lock`

A step list that drifts from the workflow turns AC-02 into fiction: the
verifier would "confirm" checks that CI never runs. A stale digest turns the
lockfile claim into fiction the same way. This script is the only guard.

Silent-skip rules (order matters): the `continue-on-error` / `if: false` check
runs **before** the `setup:` exemption, so a verification step cannot dodge the
plan mirror by renaming itself `setup: …`. Only two exact setup step names are
exempt, and each must still run its expected installer command; anything else
that starts with `setup:` — or reuses an exempt name for a different command —
fails.

Exit 0 when everything agrees, 1 with a precise diff otherwise. Unknown CLI
arguments exit 2 (an `--check` mode exists and is the default behaviour; the
flag is accepted so the plan/BUILD wording stays literal). The
`workflow_steps()` helper takes a path so `tests/test_ci_plan_sync_guard.py`
can feed it hostile fixtures.

Anchoring: symmetry with the workflow is necessary but not sufficient, because
a step deleted from both files still "mirrors" perfectly. `REQUIRED_STEPS`
therefore pins the checks that carry AC-02, and
`missing_required_steps()` reports any that vanish.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github/workflows/ci.yml"
# 2026-12-26: docs/iterations/** was removed from the work tree; the ci-plan and
# the Cargo.lock digest are live CI assets (they mirror .github/workflows/ci.yml),
# so they moved to docs/tasks/ci/ instead of being compressed away.
PLAN = ROOT / "docs/tasks/ci/ci-plan.json"
DIGEST = ROOT / "docs/tasks/ci/cargo-lock.sha256"
LOCK = ROOT / "src-tauri/Cargo.lock"

# Anchor set: the checks that must exist no matter what the workflow says.
#
# Symmetry alone is not enough. Comparing `ci.yml` to `ci-plan.json` only proves
# the two lists agree — an edit that removes a step from BOTH files agrees
# perfectly and silently drops the check (this was demonstrated in the G-SEC
# review, finding S-02 / risk R-01). The tuple set below pins the checks that
# carry AC-02, so deleting one fails here even when both files were edited
# together. Add to this set when a new mandatory check lands; never remove an
# entry to make a red build green.
REQUIRED_STEPS: frozenset[tuple[str, str, str]] = frozenset(
    {
        ("toolchain", "python3 scripts/check_toolchain.py", "."),
        ("rust", "cargo fmt --check", "src-tauri"),
        ("rust", "cargo clippy --workspace --all-targets -- -D warnings", "src-tauri"),
        ("rust", "cargo test --workspace", "src-tauri"),
        ("node", "pnpm install --frozen-lockfile", "src"),
        ("node", "pnpm run typecheck", "src"),
        ("node", "pnpm test", "src"),
        ("node", "python3 scripts/check_licenses.py", "."),
        ("sql", "python3 scripts/lint_sql.py", "."),
        ("yaml_json", "python3 tests/test_document_contracts.py", "."),
        ("yaml_json", "python3 tests/test_schema_invariants.py", "."),
        ("doc_guards", "python3 tests/test_doc_encoding.py", "."),
        ("doc_guards", "python3 tests/test_task_readiness.py", "."),
        ("doc_guards", "python3 tests/test_client_validation_contracts.py", "."),
        ("doc_guards", "python3 scripts/ci_plan_sync.py", "."),
        ("doc_guards", "python3 tests/test_ci_plan_sync_guard.py", "."),
        ("doc_guards", "cd docs && sha256sum -c SHA256SUMS.txt", "."),
    }
)


def _normalize_command(command: object) -> str:
    """Collapse internal whitespace so the anchor comparison is not whitespace-sensitive.

    The plan side is already normalized in `main()`, but this helper normalizes
    both sides itself rather than trusting the caller: a hand-edited
    `REQUIRED_STEPS` entry with a double or trailing space would otherwise turn
    into a permanent red build (G-SEC review, SEC5-05).
    """
    return " ".join(str(command).strip().split())


def missing_required_steps(plan_steps: list[dict[str, str]]) -> list[tuple[str, str, str]]:
    """Required (category, command, working_directory) triples the plan omits.

    Extra steps are allowed — a plan may check more than the anchor set. Missing
    ones are fatal: that is the whole point of anchoring.
    """
    present = {
        (
            str(step["category"]),
            _normalize_command(step["command"]),
            str(step.get("working_directory", ".")),
        )
        for step in plan_steps
    }
    anchors = {(category, _normalize_command(command), wd) for category, command, wd in REQUIRED_STEPS}
    return sorted(anchors - present)

# Exact names of the runner-preparation steps. They install dependencies and
# are intentionally not reproduced by the verifier. Anything else that presents
# itself as `setup:` is treated as a hidden verification step and rejected.
SETUP_STEPS = frozenset(
    {
        "setup: front-end dependencies",
        "setup: python deps",
    }
)

# An exempt name only exempts the installer command it is supposed to run. A
# verification step that reuses the exact name but runs something else (e.g.
# `cargo test`) must still fail, otherwise the allow-list is a rename away from
# hiding a check.
SETUP_COMMAND_PREFIXES = {
    "setup: front-end dependencies": "pnpm install",
    "setup: python deps": "python3 -m pip install",
}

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
            if not isinstance(run, str):
                # YAML resolves bare `true`/`false`/`yes`/`on` to non-strings.
                # Falling through to `.strip()` raised AttributeError with a
                # traceback: exit 1 was still fail-closed, but the diagnostic was
                # unreadable and the anchor set was never consulted (QA5-05).
                raise SystemExit(
                    f"ci_plan_sync: FAIL job {job_name} step {name!r} has a "
                    f"non-string `run:` value {run!r} ({type(run).__name__}) — "
                    "quote the command so the step can be compared and executed"
                )
            command = _normalize_command(run)
            if name.startswith("setup:"):
                if name not in SETUP_STEPS:
                    raise SystemExit(
                        f"ci_plan_sync: FAIL job {job_name} has setup step {name!r} "
                        "that is not in the exact-name allow-list "
                        f"{sorted(SETUP_STEPS)} — renaming a check to 'setup: …' "
                        "must not hide it from the plan"
                    )
                prefix = SETUP_COMMAND_PREFIXES[name]
                if not command.startswith(prefix):
                    raise SystemExit(
                        f"ci_plan_sync: FAIL job {job_name} step {name!r} runs "
                        f"{command!r}, which does not start with the expected "
                        f"installer command {prefix!r} — an exempt name must not "
                        "carry a verification command"
                    )
                continue
            cwd = step.get("working-directory", ".") or "."
            steps.append({"category": job_name, "command": command, "working_directory": cwd})
    return steps


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    """Strict CLI: an unknown flag must fail loudly, not pass as a typo'd check.

    The script has exactly one behaviour (verify and report); `--check` is
    accepted as an explicit synonym so the wording in `ci.yml` and the frozen
    plan stays literal instead of describing a flag that does not exist.
    """
    parser = argparse.ArgumentParser(
        description="Verify ci.yml, ci-plan.json and the Cargo.lock digest agree."
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify only; identical to running without arguments (default behaviour)",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    parse_args(argv)  # unknown arguments exit 2 before any file is read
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

    # Anchor check: catches a step deleted from ci.yml AND ci-plan.json at once,
    # which the symmetry comparison above cannot see (G-SEC S-02 / risk R-01).
    for category, command, working_directory in missing_required_steps(plan_steps):
        problems.append(
            "required check is absent from ci-plan.json "
            f"(deleted from workflow and plan together?): [{category}] {command} (in {working_directory})"
        )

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
