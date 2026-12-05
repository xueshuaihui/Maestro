#!/usr/bin/env python3
"""Validate the evidence package of TASK-I0.1-001 only.

Why not tests/test_i0_1_evidence.py: that script requires all seven I0.1 tasks
to be present and is therefore red by design at single-task stage
(PLAN-REVIEW (b) #6). This validator enforces the DOC-040 §2 contract for this
task AND the honesty rule: a client scenario that has not been executed keeps
the whole result NOT_TESTED.

Exit codes: 0 = package valid, 1 = invalid (with reasons on stderr).
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

TASK_ID = "TASK-I0.1-001"
ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "evidence"

STATUS_ENUM = {"PASS", "FAIL", "UNSUPPORTED", "NOT_TESTED", "BLOCKED"}
EXPECTED_SCENARIOS = [
    "CLIENT-TASK-I0.1-001-01",
    "CLIENT-TASK-I0.1-001-02",
    "CLIENT-TASK-I0.1-001-03",
    "CLIENT-TASK-I0.1-001-04",
]
REQUIRED_RESULT_KEYS = [
    "task_id",
    "status",
    "tested_at_utc",
    "environment_ref",
    "capabilities",
    "test_cases",
    "client_scenarios",
    "evidence_refs",
    "limitations",
]
REQUIRED_ENV_KEYS = ["os", "arch", "versions", "signing", "host"]
# DOC-040 §2: a host-aware task must name the host product + CLI version, the
# install channel and the ACP version it negotiated; a host-agnostic task must
# SAY it has no host and why ACP is N/A instead of leaving the fields out.
REQUIRED_HOST_KEYS = ["product", "cli_version", "install_channel", "acp_version"]
SECRET_WORDS = ("token", "secret", "password", "cookie", "api_key", "apikey")


class Problems(list):
    def add(self, message: str) -> None:
        self.append(message)


def load_json(path: Path, problems: Problems) -> dict | None:
    if not path.is_file():
        problems.add(f"missing file: {path.relative_to(ROOT)}")
        return None
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        problems.add(f"invalid JSON in {path.relative_to(ROOT)}: {exc}")
        return None


def check_environment(problems: Problems) -> None:
    data = load_json(EVIDENCE / "environment.json", problems)
    if data is None:
        return
    for key in REQUIRED_ENV_KEYS:
        if key not in data:
            problems.add(f"environment.json: missing key {key}")
    if "environment_variables" in data.get("versions", {}):
        problems.add("environment.json: must not dump environment variables")
    blob = json.dumps(data).lower()
    for word in SECRET_WORDS:
        if f'"{word}"' in blob:
            problems.add(f"environment.json: secret-like key {word} present")
    if not isinstance(data.get("versions"), dict) or not data.get("versions"):
        problems.add("environment.json: versions must be a non-empty object")

    host = data.get("host")
    if not isinstance(host, dict) or not host:
        problems.add("environment.json: host must be a non-empty object")
        return
    for key in REQUIRED_HOST_KEYS:
        value = host.get(key)
        if not isinstance(value, str) or value.strip() == "":
            problems.add(f"environment.json: host.{key} must be a non-empty string")
    if host.get("acp_version") == "not_applicable":
        reason = host.get("not_applicable_reason")
        if not isinstance(reason, str) or reason.strip() == "":
            problems.add("environment.json: host.not_applicable_reason is required when acp_version is not_applicable")


def check_result(problems: Problems) -> dict | None:
    data = load_json(EVIDENCE / "result.json", problems)
    if data is None:
        return None

    for key in REQUIRED_RESULT_KEYS:
        if key not in data:
            problems.add(f"result.json: missing key {key}")
    if data.get("task_id") != TASK_ID:
        problems.add(f"result.json: task_id is {data.get('task_id')!r}, expected {TASK_ID!r}")
    if data.get("status") not in STATUS_ENUM:
        problems.add(f"result.json: invalid status {data.get('status')!r}")
    if not isinstance(data.get("tested_at_utc"), str) or not data.get("tested_at_utc"):
        problems.add("result.json: tested_at_utc must be a non-empty string")

    env_ref = data.get("environment_ref")
    if isinstance(env_ref, str):
        if not (ROOT / env_ref).is_file():
            problems.add(f"result.json: environment_ref does not exist: {env_ref}")
    else:
        problems.add("result.json: environment_ref must be a string path")

    capabilities = data.get("capabilities")
    if not isinstance(capabilities, dict) or not capabilities:
        problems.add("result.json: capabilities must be a non-empty object")
    else:
        for name, value in capabilities.items():
            status = value.get("status") if isinstance(value, dict) else None
            if status not in STATUS_ENUM:
                problems.add(f"result.json: capability {name} has invalid status {status!r}")

    test_cases = data.get("test_cases")
    if not isinstance(test_cases, list) or not test_cases:
        problems.add("result.json: test_cases must be a non-empty list")
    else:
        for case in test_cases:
            if not isinstance(case, dict):
                problems.add("result.json: every test case must be an object")
                continue
            for key in ("id", "command", "status"):
                if key not in case:
                    problems.add(f"result.json: test case {case.get('id', '?')} missing {key}")
            if case.get("status") not in STATUS_ENUM:
                problems.add(f"result.json: test case {case.get('id', '?')} invalid status")

    scenarios = data.get("client_scenarios")
    if not isinstance(scenarios, list):
        problems.add("result.json: client_scenarios must be a list")
    else:
        ids = [item.get("scenario_id") for item in scenarios if isinstance(item, dict)]
        if ids != EXPECTED_SCENARIOS:
            problems.add(f"result.json: client_scenarios ids {ids} != {EXPECTED_SCENARIOS}")
        for item in scenarios:
            if not isinstance(item, dict):
                continue
            if item.get("status") not in STATUS_ENUM:
                problems.add(f"result.json: scenario {item.get('scenario_id')} invalid status")
            if item.get("status") != "PASS" and not item.get("reason"):
                problems.add(f"result.json: scenario {item.get('scenario_id')} needs a reason")
        if any(item.get("status") != "PASS" for item in scenarios if isinstance(item, dict)):
            if data.get("status") == "PASS":
                problems.add("result.json: status PASS while a client scenario is not PASS (DOC-044 §8)")

    refs = data.get("evidence_refs")
    if not isinstance(refs, list) or not refs:
        problems.add("result.json: evidence_refs must be a non-empty list")
    else:
        for ref in refs:
            if not isinstance(ref, str) or not (ROOT / ref).exists():
                problems.add(f"result.json: evidence_ref {ref!r} does not exist")

    limitations = data.get("limitations")
    if not isinstance(limitations, list) or not limitations:
        problems.add("result.json: limitations must be a non-empty list")
    return data


def main() -> int:
    problems = Problems()
    for name in ("summary.md", "environment.json", "result.json"):
        if not (EVIDENCE / name).is_file():
            problems.add(f"missing evidence/{name}")

    check_environment(problems)
    check_result(problems)

    if problems:
        print(f"FAIL evidence package for {TASK_ID}:", file=sys.stderr)
        for problem in problems:
            print(f" - {problem}", file=sys.stderr)
        return 1

    print(f"PASS evidence package for {TASK_ID}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
