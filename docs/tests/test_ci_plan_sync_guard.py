#!/usr/bin/env python3
"""Guard the guard: ci_plan_sync.py must reject disguised/skippable checks.

The verifier relies on ci-plan.json mirroring every verification step. These
fixtures prove five escape hatches stay closed:

  1. renaming a check to `setup: <anything>` does not hide it from the plan;
  2. a whitelisted setup step still cannot use `continue-on-error`;
  3. `if: ${{ false }}` is rejected with the same weight as `if: false`;
  4. reusing an exempt setup name for a different command (`cargo test`) is
     rejected instead of being skipped;
  5. a check deleted from the workflow AND the plan at the same time is still
     caught by the `REQUIRED_STEPS` anchor (case 5 was added after the G-SEC
     review showed symmetry alone can be satisfied by deleting both sides);
  6. whitespace-only differences between the hand-written anchors and the plan
     commands do not cause false reports;
  7. a `run:` value that YAML resolves to a non-string (bare `true`) fails with a
     readable diagnostic instead of an AttributeError traceback.

The CLI is exercised too: a typo such as `--chekc` must exit 2 (argparse), not
0, while the documented `--check` exits 0.

Run: python3 docs/tests/test_ci_plan_sync_guard.py
"""
from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "ci_plan_sync", ROOT / "scripts/ci_plan_sync.py"
)
assert SPEC and SPEC.loader
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def steps_for(step_yaml: str) -> list[dict[str, object]]:
    fixture = (
        "name: fixture\n"
        "on: push\n"
        "jobs:\n"
        "  fixture:\n"
        "    runs-on: ubuntu-latest\n"
        "    steps:\n"
        "      - uses: actions/checkout@v4\n"
        + step_yaml
    )
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "ci.yml"
        path.write_text(fixture, encoding="utf-8")
        return MODULE.workflow_steps(path)


def expect_rejection(label: str, step_yaml: str) -> None:
    try:
        steps_for(step_yaml)
    except SystemExit as error:
        message = str(error)
        assert "ci_plan_sync: FAIL" in message, (label, message)
        return
    raise AssertionError(f"{label}: workflow_steps accepted a forbidden step")


def test_renamed_check_is_rejected() -> None:
    expect_rejection(
        "setup: cargo test",
        "      - name: \"setup: cargo test\"\n        run: cargo test\n",
    )


def test_setup_with_continue_on_error_is_rejected() -> None:
    expect_rejection(
        "setup + continue-on-error",
        "      - name: \"setup: python deps\"\n"
        "        continue-on-error: true\n"
        "        run: python3 -m pip install --quiet pyyaml jsonschema\n",
    )


def test_if_false_expression_is_rejected() -> None:
    expect_rejection(
        "if: ${{ false }}",
        "      - name: cargo test\n        if: \"${{ false }}\"\n        run: cargo test\n",
    )


def test_whitelisted_setup_steps_are_excluded_without_error() -> None:
    steps = steps_for(
        "      - name: \"setup: python deps\"\n"
        "        run: python3 -m pip install --quiet pyyaml jsonschema\n"
        "      - name: rust test\n        run: cargo test\n"
    )
    assert steps == [
        {"category": "fixture", "command": "cargo test", "working_directory": "."}
    ], steps


def test_exempt_setup_name_with_verification_command_is_rejected() -> None:
    expect_rejection(
        "setup: python deps running cargo test",
        "      - name: \"setup: python deps\"\n        run: cargo test\n",
    )


def test_non_string_run_is_rejected_readably() -> None:
    # YAML turns bare `true`/`yes`/`on` into non-strings; that must produce the
    # normal FAIL diagnostic and exit 1, not an AttributeError traceback (QA5-05).
    expect_rejection(
        "bare true as run",
        "      - name: rust test\n        run: true\n",
    )


def test_cli_rejects_unknown_flags() -> None:
    completed = subprocess.run(
        [sys.executable, str(ROOT / "scripts/ci_plan_sync.py"), "--chekc"],
        capture_output=True,
        text=True,
    )
    assert completed.returncode == 2, (
        "typo'd flag must exit 2",
        completed.returncode,
        completed.stderr,
    )


def test_cli_documented_check_flag_is_accepted() -> None:
    completed = subprocess.run(
        [sys.executable, str(ROOT / "scripts/ci_plan_sync.py"), "--check"],
        capture_output=True,
        text=True,
    )
    assert completed.returncode == 0, (completed.returncode, completed.stderr)
    assert "ci_plan_sync: PASS" in completed.stdout, completed.stdout


# --- anchoring: symmetric deletion must still be caught (G-SEC S-02 / R-01) ---
#
# The symmetry check compares workflow to plan. Deleting one step from BOTH
# files leaves them in perfect agreement, so only an independent anchor can
# notice. These three cases pin that behaviour down.

def real_plan_steps() -> list[dict[str, str]]:
    payload = json.loads(MODULE.PLAN.read_text(encoding="utf-8"))
    return [
        {
            "category": step["category"],
            "command": " ".join(step["command"].strip().split()),
            "working_directory": step.get("working_directory", "."),
        }
        for step in payload["steps"]
    ]


def test_real_plan_satisfies_every_anchor() -> None:
    missing = MODULE.missing_required_steps(real_plan_steps())
    assert not missing, f"shipped ci-plan.json misses anchored checks: {missing}"
    # Non-vacuity needs an anchor count this test does NOT derive from the same
    # set it is checking: `missing_required_steps([]) == sorted(REQUIRED_STEPS)`
    # degenerates to `[] == []` once the set is emptied, so it could never fail
    # (G-SEC review, SEC5-04). A floor on the set size can.
    assert len(MODULE.REQUIRED_STEPS) >= 17, (
        "anchor set shrank or was emptied; the anchored checks no longer cover AC-02",
        len(MODULE.REQUIRED_STEPS),
    )
    assert len(MODULE.missing_required_steps([])) == len(MODULE.REQUIRED_STEPS)


def test_whitespace_differences_do_not_cause_false_reports() -> None:
    # The anchor constants are hand-written; a stray double or trailing space
    # must not turn into a permanent red build (SEC5-05).
    steps = real_plan_steps()
    for step in steps:
        step["command"] = f"  {step['command'].replace(' ', '  ')}  "
    assert MODULE.missing_required_steps(steps) == [], (
        "whitespace-only differences must not be reported as missing checks"
    )


def test_step_deleted_from_both_sides_is_rejected() -> None:
    steps = real_plan_steps()
    dropped = steps.pop(3)  # cargo test --workspace
    missing = MODULE.missing_required_steps(steps)
    assert (dropped["category"], dropped["command"], dropped["working_directory"]) in missing, (
        "a check removed from workflow AND plan must still be reported missing",
        dropped,
        missing,
    )


def test_command_swapped_for_a_harmless_noop_is_rejected() -> None:
    steps = real_plan_steps()
    steps[3]["command"] = "true"  # still symmetric, still non-empty, still exit 0
    missing = MODULE.missing_required_steps(steps)
    assert missing, "swapping a check for `true` must break the anchor set"


if __name__ == "__main__":
    test_renamed_check_is_rejected()
    test_setup_with_continue_on_error_is_rejected()
    test_if_false_expression_is_rejected()
    test_whitelisted_setup_steps_are_excluded_without_error()
    test_exempt_setup_name_with_verification_command_is_rejected()
    test_non_string_run_is_rejected_readably()
    test_cli_rejects_unknown_flags()
    test_cli_documented_check_flag_is_accepted()
    test_real_plan_satisfies_every_anchor()
    test_whitespace_differences_do_not_cause_false_reports()
    test_step_deleted_from_both_sides_is_rejected()
    test_command_swapped_for_a_harmless_noop_is_rejected()
    print("PASS ci plan sync guard: disguised setup, wrong-command setup name, "
          "continue-on-error, if:${{false}}, typo'd CLI flags, and a step deleted "
          "from workflow+plan together are all rejected")
    sys.exit(0)
