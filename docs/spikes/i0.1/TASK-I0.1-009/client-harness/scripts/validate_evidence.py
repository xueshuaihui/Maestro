#!/usr/bin/env python3
"""Validate the TASK-I0.1-009 evidence package.

Checks: task_id, status enum, one scenario per AC-01..AC-04, evidence references
exist, and no unexecuted client scenario is reported as PASS (DOC-044 §8).
Exit codes: 0 = structurally valid, 1 = invalid (reasons on stderr).
This is NOT a client gate: all client scenarios remain NOT_TESTED here.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import yaml

TASK_ID = "TASK-I0.1-009"
ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence"
STATUS_ENUM = {"PASS", "FAIL", "UNSUPPORTED", "NOT_TESTED", "BLOCKED"}
EXPECTED = {f"CLIENT-TASK-I0.1-009-0{i}": f"AC-0{i}" for i in range(1, 5)}
REQUIRED_RESULT_KEYS = [
    "task_id", "status", "tested_at_utc", "environment_ref", "capabilities",
    "test_cases", "client_scenarios", "evidence_refs", "limitations",
]


def problems_from_manifest() -> list[str]:
    problems: list[str] = []
    path = ROOT / "client-scenario.yaml"
    if not path.is_file():
        return ["missing client-scenario.yaml"]
    try:
        data = yaml.safe_load(path.read_text(encoding="utf-8"))
    except yaml.YAMLError as exc:
        return [f"client-scenario.yaml is invalid YAML: {exc}"]
    if data.get("task_id") != TASK_ID:
        problems.append("client-scenario.yaml: wrong task_id")
    scenarios = data.get("scenarios")
    if not isinstance(scenarios, list) or len(scenarios) != 4:
        problems.append("client-scenario.yaml: expected exactly 4 scenarios")
        return problems
    got = {item.get("scenario_id"): item.get("acceptance_ref") for item in scenarios}
    if got != EXPECTED:
        problems.append(f"client-scenario.yaml: AC 1:1 mismatch: {got}")
    for item in scenarios:
        if not item.get("ui_steps"):
            problems.append(f"{item.get('scenario_id')}: ui_steps must be non-empty")
        for field in ("preconditions", "expected_result", "failure_or_recovery", "cleanup_steps"):
            if field not in item:
                problems.append(f"{item.get('scenario_id')}: missing {field}")
    return problems


def main() -> int:
    problems = problems_from_manifest()
    for name in ("SUMMARY.md", "environment.json", "result.json", "zero-diff-attestation.txt"):
        if not (EVIDENCE / name).is_file():
            problems.append(f"missing evidence/{name}")

    env_path = EVIDENCE / "environment.json"
    result_path = EVIDENCE / "result.json"
    if env_path.is_file():
        try:
            env = json.loads(env_path.read_text(encoding="utf-8"))
            for key in ("os", "arch", "versions", "host"):
                if key not in env:
                    problems.append(f"environment.json: missing {key}")
        except json.JSONDecodeError as exc:
            problems.append(f"environment.json invalid: {exc}")

    if result_path.is_file():
        try:
            result = json.loads(result_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            result = {}
            problems.append(f"result.json invalid: {exc}")
        for key in REQUIRED_RESULT_KEYS:
            if key not in result:
                problems.append(f"result.json: missing {key}")
        if result.get("task_id") != TASK_ID:
            problems.append("result.json: wrong task_id")
        if result.get("status") not in STATUS_ENUM:
            problems.append(f"result.json: invalid status {result.get('status')!r}")
        scenarios = result.get("client_scenarios", [])
        if {item.get("scenario_id"): item.get("acceptance_ref") for item in scenarios} != EXPECTED:
            problems.append("result.json: AC-scenario 1:1 mismatch")
        for item in scenarios:
            status = item.get("status")
            if status not in STATUS_ENUM:
                problems.append(f"{item.get('scenario_id')}: invalid status {status!r}")
            if status == "PASS":
                problems.append(f"{item.get('scenario_id')}: implementer package cannot claim client PASS")
        for ref in result.get("evidence_refs", []):
            if not isinstance(ref, str) or not (ROOT / ref).exists():
                problems.append(f"result.json: evidence_ref missing: {ref!r}")
        mac = result.get("capabilities", {}).get("macos_e2e_regression", {})
        if mac.get("status") == "PASS":
            problems.append("macOS regression cannot be PASS on machine B")

    if problems:
        print(f"FAIL {TASK_ID} evidence package:", file=sys.stderr)
        for problem in problems:
            print(f" - {problem}", file=sys.stderr)
        return 1
    print(f"PASS {TASK_ID} evidence package (client gate NOT_TESTED)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
