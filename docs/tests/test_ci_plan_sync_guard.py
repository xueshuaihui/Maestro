#!/usr/bin/env python3
"""Guard the guard: ci_plan_sync.py must reject disguised/skippable checks.

The verifier relies on ci-plan.json mirroring every verification step. These
fixtures prove three escape hatches stay closed:

  1. renaming a check to `setup: <anything>` does not hide it from the plan;
  2. a whitelisted setup step still cannot use `continue-on-error`;
  3. `if: ${{ false }}` is rejected with the same weight as `if: false`.

Run: python3 docs/tests/test_ci_plan_sync_guard.py
"""
from __future__ import annotations

import importlib.util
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
    print("PASS ci plan sync guard: disguised setup, continue-on-error and "
          "if:${{false}} are all rejected; exact setup names stay excluded")


if __name__ == "__main__":
    test_renamed_check_is_rejected()
    test_setup_with_continue_on_error_is_rejected()
    test_if_false_expression_is_rejected()
    test_whitelisted_setup_steps_are_excluded_without_error()
    sys.exit(0)
