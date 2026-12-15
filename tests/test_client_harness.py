"""P-009 acceptance tests for scripts/client_harness.py (PROC-001 §3.5 / §4.3 / §9).

Local-only, no network, no real build, no macOS GUI:
    python3 -m unittest tests/test_client_harness.py -v

Every subprocess/filesystem boundary is injected as a FakeRunner; the real
gate_record.py module is loaded in-process and exercised against a tempfile
tree. These tests never launch a client and never fabricate a mock client.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import re
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "client_harness.py"
GATE_SCRIPT = ROOT / "scripts" / "gate_record.py"

_spec = importlib.util.spec_from_file_location("client_harness", SCRIPT)
ch = importlib.util.module_from_spec(_spec)
assert _spec.loader is not None
_spec.loader.exec_module(ch)

_gate_spec = importlib.util.spec_from_file_location("harness_test_gate_record", GATE_SCRIPT)
GATE = importlib.util.module_from_spec(_gate_spec)
assert _gate_spec.loader is not None
_gate_spec.loader.exec_module(GATE)

HEAD = "a" * 40
OTHER_HEAD = "b" * 40
SHA_RE = re.compile(r"^[0-9a-f]{64}$")


class FakeProc:
    """Minimal Popen stand-in used by FakeRunner."""

    def __init__(self, pid: int = 424242) -> None:
        self.pid = pid
        self._exit: int | None = None
        self.terminated = False
        self.killed = False
        self.waited = False

    def poll(self) -> int | None:
        return self._exit

    def terminate(self) -> None:
        self.terminated = True
        self._exit = -15

    def kill(self) -> None:
        self.killed = True
        self._exit = -9

    def wait(self, timeout: float | None = None) -> int:
        self.waited = True
        return self._exit or 0


class FakeResult:
    def __init__(self, returncode: int = 0, stdout: str = "", stderr: str = "") -> None:
        self.returncode = returncode
        self.stdout = stdout
        self.stderr = stderr


class FakeRunner:
    """Records every external call; returns scripted results. No real effect."""

    def __init__(
        self,
        *,
        existing: tuple[str, ...] = (),
        executable: tuple[str, ...] = (),
        swiftc: str | None = "/usr/bin/swiftc",
    ) -> None:
        self.calls: list[tuple] = []
        self.files: dict[str, str] = {}
        self.existing = set(existing)
        self.executable = set(executable)
        self.swiftc = swiftc
        self.default_size = 1024
        self.sizes: dict[str, int] = {}
        self.build_fail_step: str | None = None
        self.compile_exit = 0
        self.strings_text = f"maestro-desktop stable TAURI_IPC_REAL commit {HEAD}"
        self.git_head = HEAD
        self.git_status_text = ""
        self.rustc_text = "rustc 1.98.0 (abc1234 2026-01-01)"
        self.node_text = "v22.23.4"
        self.dump_queue: list[str] = []
        self.dump_text = ""
        self.press_exit = 0
        self.front_exit = 0
        self.pgrep_exit = 1
        self.pgrep_text = ""
        self.proc = FakeProc()

    # -- recording helpers -------------------------------------------------- #
    def run(self, cmd: list[str], cwd: str | None = None, env: dict | None = None) -> FakeResult:
        self.calls.append(("run", list(cmd), cwd, env))
        base = Path(cmd[0]).name
        if base in ("pnpm", "cargo", "codesign"):
            step = self._build_step_name(cmd)
            if step == self.build_fail_step:
                return FakeResult(1, stderr=f"{step} failed")
            return FakeResult(0, stdout=f"{step} ok")
        if base == "swiftc":
            return FakeResult(self.compile_exit, stderr="compile failed" if self.compile_exit else "")
        if base == "strings":
            return FakeResult(0, self.strings_text)
        if base == "git":
            if cmd[1] == "status":
                return FakeResult(0, self.git_status_text)
            return FakeResult(0, self.git_head + "\n")
        if base == "rustc":
            return FakeResult(0, self.rustc_text + "\n")
        if base == "node":
            return FakeResult(0, self.node_text + "\n")
        if base == "axctl":
            sub = cmd[1]
            if sub == "dump":
                text = self.dump_queue.pop(0) if self.dump_queue else self.dump_text
                return FakeResult(0, text)
            if sub == "press":
                return FakeResult(self.press_exit, f"PRESS[{cmd[3]}] result=0\n")
            if sub == "front":
                return FakeResult(self.front_exit, "FRONT result=0\n")
        if base == "screencapture":
            destination = cmd[-1]
            self.existing.add(destination)
            self.sizes[destination] = self.default_size
            return FakeResult(0)
        if base == "pgrep":
            return FakeResult(self.pgrep_exit, self.pgrep_text)
        return FakeResult(0)

    @staticmethod
    def _build_step_name(cmd: list[str]) -> str:
        if Path(cmd[0]).name == "pnpm":
            return "frontend-install" if cmd[1] == "install" else "frontend-build"
        if Path(cmd[0]).name == "cargo":
            return "desktop-build"
        return "codesign"

    def popen(self, cmd, cwd=None, stdout_path=None, stderr_path=None):
        self.calls.append(("popen", list(cmd), cwd))
        return self.proc

    def exists(self, path) -> bool:
        self.calls.append(("exists", str(path)))
        return str(path) in self.existing

    def is_executable(self, path) -> bool:
        self.calls.append(("is_executable", str(path)))
        return str(path) in self.executable

    def which(self, name: str) -> str | None:
        self.calls.append(("which", name))
        return self.swiftc

    def makedirs(self, path) -> None:
        self.calls.append(("makedirs", str(path)))

    def write_text(self, path, text: str) -> None:
        self.calls.append(("write_text", str(path)))
        self.files[str(path)] = text

    def read_text(self, path) -> str | None:
        self.calls.append(("read_text", str(path)))
        return self.files.get(str(path))

    def size(self, path) -> int:
        key = str(path)
        return self.sizes.get(key, self.default_size if key in self.existing else 0)

    def sleep(self, seconds: float) -> None:
        self.calls.append(("sleep", seconds))

    def action_names(self) -> list[str]:
        names: list[str] = []
        for call in self.calls:
            if call[0] == "run":
                cmd = call[1]
                base = Path(cmd[0]).name
                if base in ("pnpm", "cargo", "codesign"):
                    names.append("build:" + self._build_step_name(cmd))
                elif base == "swiftc":
                    names.append("compile_axctl")
                elif base == "strings":
                    names.append("embedded_commit")
                elif base == "git":
                    names.append("git_status" if cmd[1] == "status" else "git_head")
                elif base in ("rustc", "node"):
                    names.append("probe:" + base)
                elif base == "axctl":
                    names.append("axctl:" + cmd[1])
                elif base == "screencapture":
                    names.append("screenshot")
                elif base == "pgrep":
                    names.append("pgrep")
                else:
                    names.append(base)
            elif call[0] == "popen":
                names.append("launch")
            elif call[0] == "write_text":
                names.append("write:" + Path(call[1]).name)
            elif call[0] == "sleep":
                names.append("sleep")
            elif call[0] == "makedirs":
                names.append("mkdir")
        return names


def window_dump() -> str:
    return "AXWindow T=[Maestro Desktop Client] D=[] V=[] H=[] ID=[] A=[]\n  AXGroup T=[]..."


def button_dump() -> str:
    """AX dump where the Dev/Diagnostics button is actionable but the panel
    has not rendered the runtime tokens yet (the pre-press readiness state)."""
    return (
        window_dump()
        + f"  AXButton T=[{ch.DIAGNOSTICS_BUTTON}] D=[] V=[] H=[] ID=[] A=[AXPress]\n"
    )


def runtime_dump(commit: str = HEAD, *, mock_enabled: bool = False) -> str:
    mock_value = "ENABLED" if mock_enabled else "DISABLED"
    return (
        window_dump()
        + f"  AXStaticText T=[] D=[] V=[Commit] H=[] ID=[] A=[]\n"
        + f"  AXStaticText T=[] D=[] V=[{commit}] H=[] ID=[] A=[]\n"
        + "  AXStaticText T=[] D=[] V=[Data Source] H=[] ID=[] A=[]\n"
        + "  AXStaticText T=[] D=[] V=[TAURI_IPC_REAL] H=[] ID=[] A=[]\n"
        + "  AXStaticText T=[] D=[] V=[Mock Mode] H=[] ID=[] A=[]\n"
        + f"  AXStaticText T=[] D=[] V=[{mock_value}] H=[] ID=[] A=[]\n"
    )


def step_dump(include_mock_disabled: bool = True) -> str:
    text = window_dump() + "  AXStaticText T=[] D=[] V=[Commit] H=[] ID=[] A=[]\n"
    text += "  AXStaticText T=[] D=[] V=[TAURI_IPC_REAL] H=[] ID=[] A=[]\n"
    if include_mock_disabled:
        text += "  AXStaticText T=[] D=[] V=[DISABLED] H=[] ID=[] A=[]\n"
    return text


class HarnessTestBase(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.base = Path(self._tmp.name)
        self.root = self.base / "repo"
        for directory in ("src", "src-tauri/src", "contracts", "migrations"):
            (self.root / directory).mkdir(parents=True)
        (self.root / "src" / "main.ts").write_text("export const a = 1;\n", encoding="utf-8")
        (self.root / "src-tauri" / "src" / "main.rs").write_text("fn main() {}\n", encoding="utf-8")
        self.evidence = self.base / "evidence"
        self.target_dir = self.base / "cargo-target"
        self.binary = ch.binary_path(self.target_dir)
        self.axctl_target = self.evidence / "tools" / "axctl"
        self.scenario_path = self.base / "scenario.json"
        self.write_scenario(self.default_scenario())

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def default_scenario(self) -> dict:
        return {
            "scenario_id": "CLIENT-P009-01",
            "task_id": "TASK-P009-001",
            "app_commit": HEAD,
            "mode": "diagnostics_path",
            "steps": [
                {
                    "action": "press",
                    "target": "Dev / Diagnostics",
                    "expect_contains": ["Dev / Diagnostics"],
                },
                {
                    "action": "dump_read",
                    "target": "",
                    "expect_contains": ["Commit", "TAURI_IPC_REAL", "DISABLED"],
                },
                {"action": "screenshot", "target": "01-main.png", "expect_contains": []},
            ],
        }

    def write_scenario(self, data, suffix: str = ".json") -> Path:
        path = self.base / f"scenario{suffix}"
        if suffix == ".json":
            path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
        else:
            import yaml

            path.write_text(yaml.safe_dump(data, allow_unicode=True), encoding="utf-8")
        self.scenario_path = path
        return path

    def args(self, **overrides) -> argparse.Namespace:
        values = dict(
            scenario=str(self.scenario_path),
            head=HEAD,
            evidence_dir=str(self.evidence),
            build=True,
            dry_run=False,
            json_output=False,
            root=str(self.root),
            axctl=None,
            cargo_target_dir=str(self.target_dir),
        )
        values.update(overrides)
        return argparse.Namespace(**values)

    def runner(self) -> FakeRunner:
        runner = FakeRunner(
            existing=(str(self.binary), str(self.axctl_target)),
            executable=(str(self.axctl_target),),
        )
        runner.dump_queue = [window_dump(), button_dump(), runtime_dump()]
        runner.dump_text = step_dump()
        return runner

    def gate_json(self, runner: FakeRunner) -> dict:
        return json.loads(runner.files[str(self.evidence / "gate.json")])


# --------------------------------------------------------------------------- #
# scenario parsing / schema
# --------------------------------------------------------------------------- #
class ScenarioParsingTests(HarnessTestBase):
    def test_valid_json_scenario(self) -> None:
        scenario = ch.load_scenario(self.scenario_path)
        self.assertEqual(scenario["scenario_id"], "CLIENT-P009-01")
        self.assertEqual(scenario["app_commit"], HEAD)
        self.assertEqual(len(scenario["steps"]), 3)

    def test_valid_yaml_scenario(self) -> None:
        path = self.write_scenario(self.default_scenario(), suffix=".yaml")
        scenario = ch.load_scenario(path)
        self.assertEqual(scenario["scenario_id"], "CLIENT-P009-01")
        self.assertEqual(scenario["steps"][0]["action"], "press")

    def test_invalid_scenarios_are_rejected(self) -> None:
        base = self.default_scenario()
        cases = []
        for field in ("scenario_id", "app_commit", "mode", "task_id"):
            bad = dict(base)
            bad[field] = 123 if field != "app_commit" else "not-a-sha"
            cases.append(bad)
        bad_steps = dict(base)
        bad_steps["steps"] = []
        cases.append(bad_steps)
        bad_action = dict(base)
        bad_action["steps"] = [{"action": "api_call", "target": "x", "expect_contains": []}]
        cases.append(bad_action)
        bad_press = dict(base)
        bad_press["steps"] = [{"action": "press", "target": "", "expect_contains": []}]
        cases.append(bad_press)
        bad_expect = dict(base)
        bad_expect["steps"] = [{"action": "dump_read", "target": "", "expect_contains": "Commit"}]
        cases.append(bad_expect)
        bad_shot = dict(base)
        bad_shot["steps"] = [{"action": "screenshot", "target": "", "expect_contains": []}]
        cases.append(bad_shot)
        for index, case in enumerate(cases):
            with self.subTest(case=index):
                self.assertTrue(ch.validate_scenario(case), f"case {index} should be invalid")
        self.assertTrue(ch.validate_scenario(["not", "a", "mapping"]))

    def test_load_scenario_raises_on_invalid_json(self) -> None:
        self.scenario_path.write_text("{ not json", encoding="utf-8")
        with self.assertRaises(ch.ScenarioError):
            ch.load_scenario(self.scenario_path)

    def test_main_rejects_bad_scenario_with_exit_2(self) -> None:
        self.scenario_path.write_text('{"scenario_id": 1, "steps": []}', encoding="utf-8")
        with redirect_stderr(StringIO()):
            code = ch.main(["--scenario", str(self.scenario_path), "--dry-run"])
        self.assertEqual(code, ch.EXIT_ARGUMENT)

    def test_main_rejects_head_app_commit_conflict(self) -> None:
        with redirect_stderr(StringIO()):
            code = ch.main(
                ["--scenario", str(self.scenario_path), "--head", OTHER_HEAD, "--dry-run"]
            )
        self.assertEqual(code, ch.EXIT_ARGUMENT)

    def test_sha_agree_allows_short_head(self) -> None:
        self.assertTrue(ch.sha_agree(HEAD, HEAD[:7]))
        self.assertFalse(ch.sha_agree(HEAD, OTHER_HEAD[:7]))
        self.assertTrue(ch.sha_agree(None, HEAD))


# --------------------------------------------------------------------------- #
# dry-run: plan only, no side effects
# --------------------------------------------------------------------------- #
class DryRunTests(HarnessTestBase):
    def test_dry_run_prints_plan_and_has_no_side_effects(self) -> None:
        stdout = StringIO()
        with (
            redirect_stdout(stdout),
            mock.patch("subprocess.run", side_effect=AssertionError("subprocess in dry-run")),
            mock.patch("subprocess.Popen", side_effect=AssertionError("Popen in dry-run")),
        ):
            code = ch.main(
                [
                    "--scenario", str(self.scenario_path), "--dry-run", "--json",
                    "--head", HEAD, "--root", str(self.root),
                    "--cargo-target-dir", str(self.target_dir),
                ]
            )
        self.assertEqual(code, ch.EXIT_OK)
        plan = json.loads(stdout.getvalue())
        self.assertEqual(plan["scenario_id"], "CLIENT-P009-01")
        self.assertTrue(plan["build"]["enabled"])
        self.assertEqual(len(plan["build"]["commands"]), 4)
        self.assertIn("--offline", plan["build"]["commands"][0]["cmd"])
        self.assertEqual(plan["launch"]["binary"], str(self.binary))
        self.assertEqual(len(plan["steps"]), 3)
        self.assertEqual(plan["gate"]["method"], "real_client_operation")
        self.assertIn("no mock", plan["guarantee"])
        self.assertFalse(self.evidence.exists())
        self.assertFalse(self.binary.exists())

    def test_dry_run_human_output_contains_plan(self) -> None:
        stdout = StringIO()
        with redirect_stdout(stdout):
            code = ch.main(["--scenario", str(self.scenario_path), "--dry-run"])
        self.assertEqual(code, ch.EXIT_OK)
        text = stdout.getvalue()
        self.assertIn("Tier B client harness plan", text)
        self.assertIn("press 'Dev / Diagnostics'", text)
        self.assertIn("real_client_operation", text)


# --------------------------------------------------------------------------- #
# orchestration with FakeRunner
# --------------------------------------------------------------------------- #
class OrchestrationTests(HarnessTestBase):
    def test_full_pipeline_pass_order_and_gate(self) -> None:
        runner = self.runner()
        report = ch.run_harness(
            self.args(), runner=runner, scenario=ch.load_scenario(self.scenario_path), gate_module=GATE
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertTrue(all(step["verdict"] == "PASS" for step in report["steps"]))
        names = runner.action_names()
        self.assertLess(names.index("build:frontend-install"), names.index("launch"))
        self.assertLess(names.index("compile_axctl"), names.index("launch"))
        self.assertLess(names.index("launch"), names.index("screenshot"))
        self.assertLess(names.index("screenshot"), names.index("pgrep"))
        self.assertLess(names.index("pgrep"), names.index("write:gate.json"))
        axcalls = [name for name in names if name.startswith("axctl:")]
        self.assertEqual(
            axcalls,
            [
                "axctl:dump",     # window wait
                "axctl:front",    # real GUI front
                "axctl:dump",     # wait for Dev/Diagnostics AXButton
                "axctl:press",    # open Dev/Diagnostics
                "axctl:dump",     # runtime readback
                "axctl:press",    # scenario step 1
                "axctl:dump",     # scenario step 2
            ],
        )
        gate = self.gate_json(runner)
        self.assertEqual(gate["task_id"], "TASK-P009-001")
        self.assertEqual(gate["pr_head_sha"], HEAD)
        self.assertRegex(gate["fingerprint"], SHA_RE)
        self.assertEqual(len(gate["gates"]), 1)
        client_gate = gate["gates"][0]
        self.assertEqual(client_gate["method"], "real_client_operation")
        self.assertEqual(client_gate["verdict"], "PASS")
        self.assertEqual(client_gate["scenarios"], ["CLIENT-P009-01"])
        self.assertEqual(client_gate["screenshots"], ["screenshots/01-main.png"])
        self.assertEqual(report["gate_validation"], [])
        self.assertFalse(report["cleanup"]["residual"])
        self.assertTrue(runner.proc.terminated)
        self.assertIn("write:harness-report.json", names)

    def test_scenario_fail_yields_exit_1_and_fail_gate(self) -> None:
        runner = self.runner()
        runner.dump_text = step_dump(include_mock_disabled=False)
        report = ch.run_harness(
            self.args(), runner=runner, scenario=ch.load_scenario(self.scenario_path), gate_module=GATE
        )
        self.assertEqual(report["exit_code"], ch.EXIT_SCENARIO_FAIL)
        self.assertEqual(report["steps"][1]["verdict"], "FAIL")
        self.assertIn("DISABLED", report["steps"][1]["missing"])
        self.assertEqual(self.gate_json(runner)["gates"][0]["verdict"], "FAIL")
        self.assertIn("pgrep", runner.action_names())
        self.assertEqual(report["gate_validation"], [])

    def test_build_failure_exit_3_without_launch_or_gate(self) -> None:
        runner = self.runner()
        runner.build_fail_step = "desktop-build"
        report = ch.run_harness(
            self.args(), runner=runner, scenario=ch.load_scenario(self.scenario_path), gate_module=GATE
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("desktop-build", report["environment_error"])
        self.assertNotIn("launch", runner.action_names())
        self.assertNotIn(str(self.evidence / "gate.json"), runner.files)

    def test_missing_binary_exit_3(self) -> None:
        runner = FakeRunner(existing=(), executable=())
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("binary not found", report["environment_error"])
        self.assertNotIn("launch", runner.action_names())

    def test_missing_axctl_and_swiftc_exit_3_no_mock_fallback(self) -> None:
        runner = self.runner()
        runner.swiftc = None
        runner.existing.discard(str(self.axctl_target))
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("AXUIElement driver", report["environment_error"])
        self.assertIn("mock/API-only", report["environment_error"])
        self.assertNotIn("launch", runner.action_names())
        self.assertEqual(report["steps"], [])
        self.assertNotIn(str(self.evidence / "gate.json"), runner.files)

    def test_missing_external_axctl_exit_3(self) -> None:
        runner = self.runner()
        report = ch.run_harness(
            self.args(build=False, axctl="/definitely/not/here/axctl"),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("--axctl", report["environment_error"])
        self.assertNotIn("launch", runner.action_names())

    def test_mock_mode_enabled_in_real_gui_is_rejected(self) -> None:
        runner = self.runner()
        runner.dump_queue = [window_dump(), button_dump(), runtime_dump(mock_enabled=True)]
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("real-client identity check failed", report["environment_error"])
        axcalls = [name for name in runner.action_names() if name.startswith("axctl:")]
        self.assertEqual(
            axcalls,
            ["axctl:dump", "axctl:front", "axctl:dump", "axctl:press", "axctl:dump"],
        )
        self.assertNotIn(str(self.evidence / "gate.json"), runner.files)

    def test_embedded_commit_mismatch_exit_3(self) -> None:
        runner = self.runner()
        runner.strings_text = "maestro-desktop stable TAURI_IPC_REAL commit " + OTHER_HEAD
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("does not embed commit", report["environment_error"])
        self.assertNotIn("launch", runner.action_names())

    def test_gui_commit_mismatch_exit_3(self) -> None:
        runner = self.runner()
        runner.dump_queue = [window_dump(), button_dump(), runtime_dump(commit=OTHER_HEAD)]
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("GUI Commit does not match", report["environment_error"])
        self.assertEqual(report["steps"], [])

    def test_no_build_skips_build_commands_but_still_drives_gui(self) -> None:
        runner = self.runner()
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK)
        names = runner.action_names()
        self.assertFalse(any(name.startswith("build:") for name in names))
        self.assertIn("screenshot", names)

    def test_head_resolved_from_git_when_not_supplied(self) -> None:
        scenario = ch.load_scenario(self.scenario_path)
        scenario.pop("app_commit")
        runner = self.runner()
        report = ch.run_harness(
            self.args(build=False, head=None), runner=runner, scenario=scenario, gate_module=GATE
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK)
        self.assertEqual(report["head"], HEAD)
        self.assertIn("git_head", runner.action_names())

    def test_window_never_appears_exit_3(self) -> None:
        runner = self.runner()
        runner.dump_queue = []
        runner.dump_text = ""
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("did not appear", report["environment_error"])
        self.assertEqual(runner.action_names().count("sleep"), 90)
        self.assertIn("pgrep", runner.action_names())

    def test_process_residue_exit_3(self) -> None:
        runner = self.runner()
        runner.pgrep_exit = 0
        runner.pgrep_text = f"12345 {self.binary}\n"
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("residue", report["environment_error"])

    def test_screenshot_failure_is_scenario_fail(self) -> None:
        runner = self.runner()
        runner.default_size = 0
        report = ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_SCENARIO_FAIL)
        self.assertEqual(report["steps"][2]["verdict"], "FAIL")
        self.assertEqual(self.gate_json(runner)["gates"][0]["screenshots"], [])


# --------------------------------------------------------------------------- #
# regressions: async GUI readback + guaranteed process cleanup
# --------------------------------------------------------------------------- #
class RegressionTests(HarnessTestBase):
    def test_runtime_readback_polls_until_panel_renders(self) -> None:
        """The panel renders asynchronously: early dumps lack the runtime
        tokens, so the harness must keep polling instead of failing at once."""
        runner = self.runner()
        loading = window_dump() + "  AXStaticText T=[] V=[Loading…]\n"
        # window wait; button-ready poll; two loading dumps; rendered panel.
        runner.dump_queue = [window_dump(), button_dump(), loading, loading, runtime_dump()]
        report = ch.run_harness(
            self.args(build=False), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        axcalls = [n for n in runner.action_names() if n.startswith("axctl:")]
        # window wait + button-ready poll + 3 runtime polls + scenario dump_read = 6 dumps.
        self.assertEqual(axcalls.count("axctl:dump"), 6)
        self.assertEqual(runner.action_names().count("sleep"), 2)
        self.assertIn(HEAD, report["runtime_readback"]["dump_tail"])
        self.assertNotIn("timed out", str(report["environment_error"]))

    def test_runtime_readback_timeout_when_panel_never_renders(self) -> None:
        """If the panel never renders, polling must stop at the timeout and
        fail with exit 3 plus a last-dump summary (no gate archive)."""
        runner = self.runner()
        loading = window_dump() + "  AXStaticText T=[] V=[Loading…]\n"
        # window appears, button is ready, but the panel never renders tokens.
        runner.dump_queue = [window_dump(), button_dump()]
        runner.dump_text = loading
        report = ch.run_harness(
            self.args(build=False), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("timed out", report["environment_error"])
        self.assertIn("Loading", report["runtime_readback"]["dump_tail"])
        axcalls = [n for n in runner.action_names() if n.startswith("axctl:")]
        self.assertEqual(axcalls.count("axctl:dump"), ch.RUNTIME_POLL_ATTEMPTS + 2)
        self.assertEqual(report["steps"], [])
        self.assertNotIn(str(self.evidence / "gate.json"), runner.files)

    def test_diagnostics_button_wait_and_press_retry_succeeds(self) -> None:
        """BLOCKER-1 regression: the AXButton enters the tree late and the
        first AXPress returns rc=3 ELEMENT_NOT_FOUND. The harness must poll for
        the button, check the press return code, retry, then continue."""
        runner = self.runner()
        no_button = window_dump()  # button not yet present in the AX tree
        button = button_dump()
        dumps = iter([window_dump(), no_button, button, button, runtime_dump(), step_dump()])
        press_rc = iter([3, 0])
        press_seen: list[int] = []
        original_run = runner.run

        def scripted(cmd, cwd=None):
            runner.calls.append(("run", list(cmd), cwd))
            base = Path(cmd[0]).name
            if base == "axctl" and cmd[1] == "dump":
                return FakeResult(0, next(dumps, step_dump()))
            if base == "axctl" and cmd[1] == "press":
                rc = next(press_rc, 0)
                press_seen.append(rc)
                return FakeResult(rc, f"PRESS[{cmd[3]}] rc={rc}\n")
            return original_run(cmd, cwd)

        runner.run = scripted
        report = ch.run_harness(
            self.args(build=False), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        # diagnostics press: rc=3 then retried with rc=0; scenario press stays rc=0
        self.assertEqual(press_seen[:2], [3, 0])
        self.assertNotIn("diagnostics button", str(report["environment_error"]))
        self.assertTrue(all(s["verdict"] == "PASS" for s in report["steps"]))

    def test_diagnostics_button_press_failure_times_out(self) -> None:
        """Continuous AXPress rc=3 must raise HarnessEnvError with a last-dump
        summary; press failures must never be silently ignored."""
        runner = self.runner()
        button = button_dump()
        original_run = runner.run

        def always_fail(cmd, cwd=None):
            runner.calls.append(("run", list(cmd), cwd))
            base = Path(cmd[0]).name
            if base == "axctl" and cmd[1] == "dump":
                return FakeResult(0, button)
            if base == "axctl" and cmd[1] == "press":
                return FakeResult(3, f"PRESS[{cmd[3]}] ELEMENT_NOT_FOUND\n")
            return original_run(cmd, cwd)

        runner.run = always_fail
        report = ch.run_harness(
            self.args(build=False), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        err = report["environment_error"]
        self.assertIn("diagnostics button", err)
        self.assertIn("last press rc=3", err)
        self.assertIn("Dev / Diagnostics", err)  # last-dump summary attached
        self.assertEqual(
            runner.action_names().count("axctl:press"), ch.BUTTON_READY_ATTEMPTS
        )
        self.assertEqual(report["steps"], [])
        self.assertNotIn(str(self.evidence / "gate.json"), runner.files)

    def test_process_reaped_when_launch_raises_after_popen(self) -> None:
        """The exact Verifier failure: launch_client raises after popen (here
        AXPress crashes). The process handle must still reach finally and be
        killed instead of being left as a residual process."""
        runner = self.runner()
        original_run = runner.run

        def boom(cmd, cwd=None):
            if Path(cmd[0]).name == "axctl" and cmd[1] == "press":
                raise RuntimeError("AXPress crashed")
            return original_run(cmd, cwd)

        runner.run = boom
        report = ch.run_harness(
            self.args(build=False), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("RuntimeError", report["environment_error"])
        self.assertTrue(report["cleanup"]["started"])
        self.assertTrue(runner.proc.terminated or runner.proc.killed)
        self.assertIn("pgrep", runner.action_names())

    def test_process_reaped_when_execute_steps_raises(self) -> None:
        """An unexpected exception mid-scenario must also reach finally and
        reap the process (no residual client on any path)."""
        runner = self.runner()
        original_run = runner.run

        def boom(cmd, cwd=None):
            if Path(cmd[0]).name == "screencapture":
                raise ValueError("screenshot driver crashed")
            return original_run(cmd, cwd)

        runner.run = boom
        report = ch.run_harness(
            self.args(build=False), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("ValueError", report["environment_error"])
        self.assertTrue(report["cleanup"]["started"])
        self.assertTrue(runner.proc.terminated or runner.proc.killed)
        self.assertFalse(report["cleanup"]["residual"])


# --------------------------------------------------------------------------- #
# CLI-level JSON output and offline assertion
# --------------------------------------------------------------------------- #
class CliTests(HarnessTestBase):
    def test_main_json_output_and_offline_flags(self) -> None:
        runner = self.runner()
        stdout = StringIO()
        with (
            redirect_stdout(stdout),
            mock.patch.object(ch, "Runner", return_value=runner),
        ):
            code = ch.main(
                [
                    "--scenario", str(self.scenario_path),
                    "--head", HEAD,
                    "--evidence-dir", str(self.evidence),
                    "--root", str(self.root),
                    "--cargo-target-dir", str(self.target_dir),
                    "--json",
                ]
            )
        self.assertEqual(code, ch.EXIT_OK)
        report = json.loads(stdout.getvalue())
        self.assertEqual(report["exit_code"], 0)
        self.assertEqual(report["gate"]["gates"][0]["verdict"], "PASS")
        install_cmd = next(
            call[1] for call in runner.calls
            if call[0] == "run" and call[1][0] == "pnpm" and call[1][1] == "install"
        )
        self.assertIn("--offline", install_cmd)
        self.assertIn("--frozen-lockfile", install_cmd)

    def test_generated_gate_record_passes_real_gate_record_check(self) -> None:
        runner = self.runner()
        ch.run_harness(
            self.args(build=False),
            runner=runner,
            scenario=ch.load_scenario(self.scenario_path),
            gate_module=GATE,
        )
        record = self.gate_json(runner)
        problems = GATE.validate_record(
            record,
            current_fp=GATE.compute_fingerprint(self.root),
            required_methods=("real_client_operation",),
            expected_head=HEAD,
        )
        self.assertEqual(problems, [])


# --------------------------------------------------------------------------- #
# build reuse: one shared CARGO_TARGET_DIR, and --build auto (docs/46 §3.5)
# --------------------------------------------------------------------------- #
class BuildReuseTests(HarnessTestBase):
    """A cached release binary may only be reused when it is *provably* the
    binary for this commit. Everything short of proof must rebuild: reusing the
    wrong binary would poison the evidence chain, which is worse than slow."""

    def seed_stamp(self, runner: FakeRunner, **overrides) -> dict:
        payload = {
            "commit": HEAD,
            "cargo_target_dir": str(ch.normalise_target_dir(self.target_dir)),
            "toolchain": ch.toolchain_fingerprint(runner),
        }
        payload.update(overrides)
        runner.files[str(ch.build_stamp_path(self.target_dir))] = json.dumps(payload)
        return payload

    def build_names(self, runner: FakeRunner) -> list[str]:
        return [n for n in runner.action_names() if n.startswith("build:")]

    def test_auto_builds_when_stamp_is_missing(self) -> None:
        runner = self.runner()
        report = ch.run_harness(
            self.args(build=None), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(len(self.build_names(runner)), 4)
        self.assertTrue(report["build_decision"]["ran"])
        self.assertFalse(report["build_decision"]["fresh"])
        self.assertTrue(any("stamp missing" in r for r in report["build_decision"]["reasons"]))

    def test_auto_skips_build_when_binary_is_provably_fresh(self) -> None:
        runner = self.runner()
        self.seed_stamp(runner)
        report = ch.run_harness(
            self.args(build=None), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(self.build_names(runner), [])
        self.assertFalse(report["build_decision"]["ran"])
        self.assertTrue(report["build_decision"]["fresh"])
        self.assertEqual(report["build_decision"]["reasons"], [])
        # The GUI gate must still pass: skipping the build never skips the work.
        self.assertEqual(self.gate_json(runner)["gates"][0]["verdict"], "PASS")

    def test_auto_still_verifies_embedded_commit_when_build_is_skipped(self) -> None:
        """A stale binary must never be accepted just because it exists."""
        runner = self.runner()
        self.seed_stamp(runner)
        runner.strings_text = "maestro-desktop commit " + OTHER_HEAD
        report = ch.run_harness(
            self.args(build=None), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertIn("does not embed commit", report["environment_error"])
        self.assertNotIn("launch", runner.action_names())

    def test_auto_rebuilds_when_worktree_is_dirty(self) -> None:
        runner = self.runner()
        self.seed_stamp(runner)
        runner.git_status_text = " M scripts/client_harness.py\n"
        report = ch.run_harness(
            self.args(build=None), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(len(self.build_names(runner)), 4)
        self.assertTrue(any("uncommitted" in r for r in report["build_decision"]["reasons"]))

    def test_auto_ignores_its_own_evidence_output(self) -> None:
        """The harness writes gate.json / screenshots / logs into the evidence
        dir, which is *inside* the repo in normal use. Counting that as a dirty
        worktree would rebuild on every single round — the cost this switch
        exists to remove."""
        runner = self.runner()
        self.seed_stamp(runner)
        evidence = self.root / "evidence" / "client_harness" / "CLIENT-P009-01"
        evidence.mkdir(parents=True)
        runner.git_status_text = "?? evidence/\n"
        report = ch.run_harness(
            self.args(build=None, evidence_dir=str(evidence), axctl=str(self.axctl_target)), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(self.build_names(runner), [])
        self.assertTrue(report["build_decision"]["fresh"])
        self.assertEqual(report["build_decision"]["reasons"], [])

    def test_auto_still_rebuilds_for_edits_outside_evidence(self) -> None:
        runner = self.runner()
        self.seed_stamp(runner)
        evidence = self.root / "evidence" / "client_harness" / "CLIENT-P009-01"
        evidence.mkdir(parents=True)
        runner.git_status_text = "?? evidence/\n M docs/46_plan.md\n"
        report = ch.run_harness(
            self.args(build=None, evidence_dir=str(evidence), axctl=str(self.axctl_target)), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(len(self.build_names(runner)), 4)
        reason = " ".join(report["build_decision"]["reasons"])
        self.assertIn("docs/46_plan.md", reason)
        self.assertNotIn("evidence/", reason)

    def test_dirty_paths_filters_evidence_and_keeps_sources(self) -> None:
        root = self.root
        status = (
            "?? evidence/\n"
            " M src/main.ts\n"
            'R  old/name.ts -> new/name.ts\n'
            "?? evidence-tmp/\n"
        )
        self.assertEqual(
            ch.dirty_paths(status, root, ignore_paths=(root / "evidence",)),
            ["src/main.ts", "new/name.ts", "evidence-tmp"],
        )

    def test_gitignore_anchors_the_harness_output_dir(self) -> None:
        """An unanchored ``evidence/`` silently swallows the tracked
        ``tests/evidence/`` tree — every committed verification record would
        become invisible to git status, and new ones unaddable."""
        text = (Path(ch.__file__).resolve().parents[1] / ".gitignore").read_text(encoding="utf-8")
        patterns = [line.strip() for line in text.splitlines() if line.strip() and not line.startswith("#")]
        self.assertIn("/evidence/", patterns)
        self.assertNotIn("evidence/", patterns)

    def test_dirty_paths_ignores_output_outside_the_repo(self) -> None:
        outside = self.base / "elsewhere" / "round1"
        self.assertEqual(ch.dirty_paths("?? evidence/\n", self.root, (outside,)), ["evidence"])
        self.assertEqual(ch.dirty_paths("", self.root, (outside,)), [])

    def test_auto_rebuilds_when_stamp_commit_differs(self) -> None:
        runner = self.runner()
        self.seed_stamp(runner, commit=OTHER_HEAD)
        report = ch.run_harness(
            self.args(build=None), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(len(self.build_names(runner)), 4)
        self.assertTrue(any("does not match head" in r for r in report["build_decision"]["reasons"]))

    def test_auto_rebuilds_when_toolchain_changed(self) -> None:
        runner = self.runner()
        self.seed_stamp(runner, toolchain={"rustc": "rustc 1.90.0 (old 2025-01-01)", "node": "v20.0.0"})
        report = ch.run_harness(
            self.args(build=None), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(len(self.build_names(runner)), 4)
        self.assertTrue(any("rustc/node" in r for r in report["build_decision"]["reasons"]))

    def test_auto_rebuilds_when_target_dir_changed(self) -> None:
        runner = self.runner()
        self.seed_stamp(runner, cargo_target_dir="/somewhere/else")
        report = ch.run_harness(
            self.args(build=None), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(len(self.build_names(runner)), 4)
        self.assertTrue(any("CARGO_TARGET_DIR" in r for r in report["build_decision"]["reasons"]))

    def test_forced_build_ignores_a_fresh_cache(self) -> None:
        runner = self.runner()
        self.seed_stamp(runner)
        report = ch.run_harness(
            self.args(build=True), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(len(self.build_names(runner)), 4)
        self.assertEqual(report["build_decision"]["mode"], "always")
        self.assertTrue(report["build_decision"]["ran"])

    def test_no_build_never_probes_or_builds(self) -> None:
        runner = self.runner()
        report = ch.run_harness(
            self.args(build=False), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        self.assertEqual(self.build_names(runner), [])
        self.assertEqual(report["build_decision"]["mode"], "never")
        self.assertNotIn("probe:rustc", runner.action_names())

    def test_cargo_build_gets_the_shared_cargo_target_dir(self) -> None:
        runner = self.runner()
        ch.run_harness(
            self.args(build=True), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        cargo_calls = [
            call for call in runner.calls
            if call[0] == "run" and Path(call[1][0]).name == "cargo"
        ]
        self.assertEqual(len(cargo_calls), 1)
        _, cmd, _, env = cargo_calls[0]
        self.assertIn("--release", cmd)
        self.assertEqual(env, {"CARGO_TARGET_DIR": str(ch.normalise_target_dir(self.target_dir))})

    def test_successful_build_writes_a_stamp_for_the_next_round(self) -> None:
        runner = self.runner()
        report = ch.run_harness(
            self.args(build=True), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_OK, report.get("environment_error"))
        stamp = json.loads(runner.files[str(ch.build_stamp_path(self.target_dir))])
        self.assertEqual(stamp["commit"], HEAD)
        self.assertEqual(stamp["cargo_target_dir"], str(ch.normalise_target_dir(self.target_dir)))
        self.assertIn("rustc", stamp["toolchain"])

    def test_failed_build_leaves_no_stamp(self) -> None:
        runner = self.runner()
        runner.build_fail_step = "desktop-build"
        report = ch.run_harness(
            self.args(build=True), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        self.assertEqual(report["exit_code"], ch.EXIT_ENV)
        self.assertNotIn(str(ch.build_stamp_path(self.target_dir)), runner.files)

    def test_timings_are_recorded_on_every_path(self) -> None:
        runner = self.runner()
        report = ch.run_harness(
            self.args(build=True), runner=runner,
            scenario=ch.load_scenario(self.scenario_path), gate_module=GATE,
        )
        timings = report["timings"]
        for key in ("build_seconds", "launch_seconds", "steps_seconds", "total_seconds"):
            self.assertIn(key, timings)
            self.assertIsInstance(timings[key], float)
        persisted = json.loads(runner.files[str(self.evidence / "harness-report.json")])
        self.assertEqual(persisted["timings"]["total_seconds"], timings["total_seconds"])

    def test_dry_run_reports_auto_mode_and_shared_target_dir(self) -> None:
        stdout = StringIO()
        with (
            redirect_stdout(stdout),
            mock.patch("subprocess.run", side_effect=AssertionError("subprocess in dry-run")),
        ):
            code = ch.main(
                [
                    "--scenario", str(self.scenario_path), "--dry-run", "--json",
                    "--head", HEAD, "--root", str(self.root),
                    "--cargo-target-dir", str(self.target_dir),
                ]
            )
        self.assertEqual(code, ch.EXIT_OK)
        plan = json.loads(stdout.getvalue())
        self.assertEqual(plan["build"]["mode"], "auto")
        self.assertEqual(plan["build"]["cargo_target_dir"], str(self.target_dir))
        desktop = next(c for c in plan["build"]["commands"] if c["name"] == "desktop-build")
        self.assertEqual(desktop["env"], {"CARGO_TARGET_DIR": str(self.target_dir)})
        # auto mode must not run freshness probes during a dry run
        self.assertFalse(any("rustc" in c["cmd"] for c in plan["build"]["commands"]))


if __name__ == "__main__":
    unittest.main()
