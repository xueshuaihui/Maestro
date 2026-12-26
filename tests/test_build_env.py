"""Tests for scripts/build_env.sh (PROC-001 P-011).

All subprocesses run with an isolated temporary HOME so the real
~/maestro-target is never touched. No network access; --check/--print/--export
must not create any directory.
"""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "build_env.sh"


class BuildEnvTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.home = self._tmp.name
        self.env = os.environ.copy()
        self.env["HOME"] = self.home
        self.env.pop("MAESTRO_CARGO_TARGET_DIR", None)
        self.default_target = os.path.join(self.home, "maestro-target")

    def tearDown(self):
        self._tmp.cleanup()

    def run_script(self, *args, env=None, mutate_env=None):
        run_env = (env if env is not None else self.env).copy()
        if mutate_env:
            run_env.update(mutate_env)
        return subprocess.run(
            ["bash", str(SCRIPT), *args],
            env=run_env,
            capture_output=True,
            text=True,
            # 30s 不够：每次用例都用全新的 HOME，`pnpm store path` 在空 HOME 下首次
            # 初始化 store（含 registry/config 探测）实测可到 30–60s，会周期性 timeout。
            timeout=120,
        )

    def test_check_default(self):
        p = self.run_script("--check")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("CARGO_TARGET_DIR=" + self.default_target, p.stdout)
        self.assertIn("PNPM_STORE_POLICY=global", p.stdout)

    def test_print_only_value(self):
        p = self.run_script("--print")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(p.stdout.strip(), self.default_target)

    def test_export_is_valid_shell(self):
        p = self.run_script("--export")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(p.stdout.strip().startswith("export CARGO_TARGET_DIR="), p.stdout)
        eval_cmd = 'eval "$(bash "$1" --export)" && printf "%s" "$CARGO_TARGET_DIR"'
        r = subprocess.run(
            ["bash", "-c", eval_cmd, "_", str(SCRIPT)],
            env=self.env,
            capture_output=True,
            text=True,
            # 30s 不够：每次用例都用全新的 HOME，`pnpm store path` 在空 HOME 下首次
            # 初始化 store（含 registry/config 探测）实测可到 30–60s，会周期性 timeout。
            timeout=120,
        )
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout.strip(), self.default_target)

    def test_override(self):
        custom = os.path.join(self.home, "custom-target")
        p = self.run_script("--print", mutate_env={"MAESTRO_CARGO_TARGET_DIR": custom})
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(p.stdout.strip(), custom)
        c = self.run_script("--check", mutate_env={"MAESTRO_CARGO_TARGET_DIR": custom})
        self.assertEqual(c.returncode, 0, c.stderr)
        self.assertIn("CARGO_TARGET_DIR=" + custom, c.stdout)

    def test_no_side_effects(self):
        for args in (("--check",), ("--print",), ("--export",)):
            with self.subTest(args=args):
                p = self.run_script(*args)
                self.assertEqual(p.returncode, 0, p.stderr)
                self.assertFalse(os.path.exists(self.default_target), args)

    def test_ensure_creates_only_when_asked(self):
        p = self.run_script("--ensure", "--check")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(os.path.isdir(self.default_target))

    def test_bad_relative_override_is_env_error(self):
        p = self.run_script("--check", mutate_env={"MAESTRO_CARGO_TARGET_DIR": "relative/path"})
        self.assertEqual(p.returncode, 3, p.stderr)

    def test_unknown_arg_is_argument_error(self):
        p = self.run_script("--bogus")
        self.assertEqual(p.returncode, 2)
        self.assertIn("unknown argument", p.stderr)

    def test_conflicting_modes_are_argument_error(self):
        p = self.run_script("--check", "--print")
        self.assertEqual(p.returncode, 2)

    def test_help(self):
        p = self.run_script("--help")
        self.assertEqual(p.returncode, 0, p.stderr)
        for flag in ("--check", "--export", "--print", "--ensure"):
            self.assertIn(flag, p.stdout)


if __name__ == "__main__":
    unittest.main()
