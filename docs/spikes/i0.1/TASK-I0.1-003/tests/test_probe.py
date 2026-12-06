# -*- coding: utf-8 -*-
"""TC-001 / TC-015 coverage for the TASK-I0.1-003 DSH probe.

Covers success / failure / boundary / recovery paths:

* TC-001 (首次启动扫描 / repeatable startup): three serial spawn -> initialize
  handshake -> stdin close -> exit 0 cycles, all succeeding.
* Exit code matrix: ok = 0, missing profile = 1, missing/unknown flag = 1.
* AC-02 stdio separation: success path stdout is exactly one valid NDJSON
  line with 0 stderr bytes; failure path writes only to stderr.
* AC-03 sentinel: an injected canary environment variable never leaks into
  stdout/stderr.
* NDJSON frame construction/parsing: pure logic, no child processes.
* DSH unavailable: tests skip explicitly (skipUnless) — never a fake PASS.

Every test that spawns DSH is skipped when the probe cannot locate node +
@deepseek-ai/dsh (e.g. machine A, which has no DSH).
"""

from __future__ import annotations

import os
import sys
import unittest
from pathlib import Path

SPIKE_DIR = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SPIKE_DIR))

import probe  # noqa: E402  (path set above)

_DSH = probe.locate_dsh()
DSH_AVAILABLE = bool(_DSH.get("available"))

REASON = "DSH (node + @deepseek-ai/dsh) not available on this machine"


def _handshake(node: str, bin_js: str, env: dict | None = None):
    return probe.handshake_once(node, bin_js, env=env)


class NdjsonFrameTests(unittest.TestCase):
    """Pure-logic NDJSON construction/parsing (no child processes)."""

    def test_frame_is_single_lf_terminated_line(self):
        frame = probe.ndjson_dumps(probe.INIT_REQUEST)
        self.assertTrue(frame.endswith(b"\n"))
        self.assertNotIn(b"\r", frame)
        self.assertEqual(frame.count(b"\n"), 1)
        self.assertIn(b'"method":"initialize"', frame)

    def test_roundtrip(self):
        obj = {"jsonrpc": "2.0", "id": 7, "method": "x", "params": {"a": 1}}
        self.assertEqual(probe.ndjson_parse(probe.ndjson_dumps(obj)), obj)

    def test_parse_rejects_garbage_without_raising(self):
        self.assertIsNone(probe.ndjson_parse(b"not json\n"))
        self.assertIsNone(probe.ndjson_parse(b""))
        self.assertIsNone(probe.ndjson_parse(b"[1,2,3]\n"))  # non-object
        self.assertIsNone(probe.ndjson_parse(b'{"bad": "\xff"}\n'))  # invalid UTF-8

    def test_parse_accepts_multibyte_content(self):
        frame = probe.ndjson_dumps({"name": "深度求索"})
        self.assertEqual(probe.ndjson_parse(frame)["name"], "深度求索")


class EnvironmentBootstrapTests(unittest.TestCase):
    """Vacuum-environment adaptation: derived values, no invention."""

    def test_system_root_derivation(self):
        f = probe._system_root_from_system_dir
        self.assertEqual(f(r"C:\Windows\System32"), r"C:\Windows")
        self.assertEqual(f(r"C:\wInDoWs\SYSTEM32"), r"C:\wInDoWs")
        self.assertIsNone(f(r"\System32"))
        self.assertIsNone(f(r"C:\Windows"))
        self.assertIsNone(f(""))

    def test_version_key_sorts_numerically(self):
        names = ["v22.9.1", "22.23.4-6", "10.0.0"]
        self.assertEqual(max(names, key=probe._version_key), "22.23.4-6")

    def test_minimal_child_env_has_required_vars(self):
        probe.ensure_minimal_environment()
        env = probe.minimal_child_env()
        for key in ("SYSTEMROOT", "PATH", "TEMP", "TMP", "COMSPEC"):
            self.assertTrue(env.get(key), f"missing {key}")
        self.assertNotIn(probe.CANARY_ENV_NAME, env)

    def test_canary_extra_is_injected(self):
        env = probe.minimal_child_env(extra={probe.CANARY_ENV_NAME: probe.CANARY_VALUE})
        self.assertEqual(env.get(probe.CANARY_ENV_NAME), probe.CANARY_VALUE)


@unittest.skipUnless(DSH_AVAILABLE, REASON)
class RepeatableStartupTests(unittest.TestCase):
    """TC-001 / AC-01: repeatable startup on the designated test machine."""

    def test_three_serial_handshakes_all_succeed(self):
        result = probe.scenario_repeatable_startup(_DSH)
        self.assertTrue(result["ok"], result)
        self.assertTrue(result["repeatable"])
        self.assertEqual(len(result["attempts"]), 3)
        for attempt in result["attempts"]:
            self.assertTrue(attempt["ok"], attempt)
            self.assertEqual(attempt["agent"], probe.EXPECTED_AGENT_NAME)
            self.assertEqual(attempt["protocol_version"], 1)
            self.assertEqual(attempt["exit_code"], 0)

    def test_scenario_object_shape_matches_executor_contract(self):
        result = probe.scenario_repeatable_startup(_DSH)
        self.assertIn("scenario", result)
        self.assertIn("attempts", result)
        for attempt in result["attempts"]:
            for key in ("index", "ok", "agent", "exit_code"):
                self.assertIn(key, attempt)


@unittest.skipUnless(DSH_AVAILABLE, REASON)
class ExitCodeMatrixTests(unittest.TestCase):
    """Failure/boundary path of the launch command: exit codes."""

    def test_ok_handshake_exits_zero(self):
        run = _handshake(_DSH["node"], _DSH["bin_js"])
        self.assertEqual(run["exit_code"], 0)
        self.assertTrue(run["ok"])

    def test_missing_profile_exits_one_with_stderr(self):
        run = probe.run_dsh(_DSH["node"], _DSH["bin_js"],
                            ["--profile", "no-such-profile", "--help"])
        self.assertEqual(run["exit_code"], 1)
        self.assertTrue(run["stderr"])  # JS stack, tail 'Node.js v22.23.4'

    def test_no_args_exits_one_with_usage_error(self):
        run = probe.run_dsh(_DSH["node"], _DSH["bin_js"], [])
        self.assertEqual(run["exit_code"], 1)
        first_line = run["stderr"].splitlines()[0]
        self.assertIn(b"--profile <name> is required", first_line)

    def test_unknown_flag_exits_one(self):
        run = probe.run_dsh(_DSH["node"], _DSH["bin_js"],
                            ["--profile", "acp", "--definitely-not-a-flag"])
        self.assertEqual(run["exit_code"], 1)


@unittest.skipUnless(DSH_AVAILABLE, REASON)
class StdioSeparationTests(unittest.TestCase):
    """AC-02: stdout / stderr separation on success and failure paths."""

    def test_success_path_stdout_single_valid_ndjson_stderr_empty(self):
        run = _handshake(_DSH["node"], _DSH["bin_js"])
        self.assertEqual(run["stdout_lines"], 1)
        self.assertTrue(run["valid_response"])
        self.assertEqual(run["stderr_bytes"], 0)
        parsed = probe.ndjson_parse(run["stdout"])
        self.assertEqual(parsed["id"], 1)
        self.assertEqual(parsed["result"]["protocolVersion"], 1)
        self.assertEqual(parsed["result"]["agentInfo"]["name"],
                         probe.EXPECTED_AGENT_NAME)
        self.assertIn("authMethods", parsed["result"])

    def test_failure_path_errors_go_to_stderr_only(self):
        run = probe.run_dsh(_DSH["node"], _DSH["bin_js"],
                            ["--profile", "no-such-profile", "--help"])
        self.assertEqual(run["exit_code"], 1)
        self.assertEqual(run["stdout"], b"")
        self.assertTrue(run["stderr"])

    def test_stdio_separation_scenario_passes(self):
        result = probe.scenario_stdio_separation(_DSH)
        self.assertTrue(result["ok"], result)
        self.assertTrue(result["success_path"]["ok"])
        self.assertTrue(result["failure_path"]["ok"])
        self.assertEqual(result["failure_path"]["stdout_bytes"], 0)
        self.assertGreater(result["failure_path"]["stderr_bytes"], 0)


@unittest.skipUnless(DSH_AVAILABLE, REASON)
class EnvLeakSanitationTests(unittest.TestCase):
    """AC-03: injected sentinel never leaks into stdout/stderr."""

    def test_canary_does_not_leak(self):
        result = probe.scenario_env_leak_sanitation(_DSH)
        self.assertTrue(result["ok"], result)
        self.assertFalse(result["canary_found"])

    def test_handshake_still_succeeds_with_canary_present(self):
        env = probe.minimal_child_env(
            extra={probe.CANARY_ENV_NAME: probe.CANARY_VALUE})
        run = _handshake(_DSH["node"], _DSH["bin_js"], env=env)
        self.assertTrue(run["ok"])
        self.assertNotIn(probe.CANARY_VALUE.encode(), run["stdout"])
        self.assertNotIn(probe.CANARY_VALUE.encode(), run["stderr"])


@unittest.skipUnless(DSH_AVAILABLE, REASON)
class LocateDshTests(unittest.TestCase):
    """Recovery/boundary: explicit overrides take precedence; failure is
    reported as available=false, never as a spoofed success."""

    def test_located_install_has_both_paths(self):
        self.assertTrue(Path(_DSH["node"]).is_file(), _DSH["node"])
        self.assertTrue(Path(_DSH["bin_js"]).is_file(), _DSH["bin_js"])
        self.assertIn(_DSH["source"], ("workbuddy-embedded", "system-npm",
                                       "explicit-flags"))

    def test_bad_override_reports_not_found(self):
        result = probe.locate_dsh(node_override="Z:\\no\\node.exe",
                                  dsh_override="Z:\\no\\bin.js")
        self.assertFalse(result["available"])
        self.assertEqual(result["error_code"], "DSH_NOT_FOUND")


if __name__ == "__main__":
    unittest.main()
