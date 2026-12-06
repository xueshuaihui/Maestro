#!/usr/bin/env python3
"""Guard the guard: ci_plan_sync.py must reject disguised/skippable checks.

The verifier relies on ci-plan.json mirroring every verification step. These
fixtures prove four escape hatches stay closed:

  1. renaming a check to `setup: <anything>` does not hide it from the plan;
  2. a whitelisted setup step still cannot use `continue-on-error`;
  3. `if: ${{ false }}` is rejected with the same weight as `if: false`;
  4. reusing an exempt setup name for a different command (`cargo test`) is
     rejected instead of being skipped.

The CLI is exercised too: a typo such as `--chekc` must exit 2 (argparse), not
0, while the documented `--check` exits 0.

Run: python3 docs/tests/test_ci_plan_sync_guard.py
"""
from __future__ import annotations

import importlib.util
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


if __name__ == "__main__":
    test_renamed_check_is_rejected()
    test_setup_with_continue_on_error_is_rejected()
    test_if_false_expression_is_rejected()
    test_whitelisted_setup_steps_are_excluded_without_error()
    test_exempt_setup_name_with_verification_command_is_rejected()
    test_cli_rejects_unknown_flags()
    test_cli_documented_check_flag_is_accepted()
    print("PASS ci plan sync guard: disguised setup, wrong-command setup name, "
          "continue-on-error, if:${{false}} and typo'd CLI flags are all rejected")
    sys.exit(0)
