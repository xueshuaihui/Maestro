"""Unit tests for scripts/dor_precheck.py (PROC-001 P-003).

Every test uses tempfile directories / dict specs and the module's pure check
functions; no network, no writes into the repository, no side effects. The
single real-repository test only reads a completed task's record and asserts a
structured result — it never mutates state.
"""
from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parents[1] / "scripts"
REPO_ROOT = SCRIPTS_DIR.parent

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _docs_offline import TAG as DOCS_RESET_TAG  # noqa: E402


def _load_module():
    spec = importlib.util.spec_from_file_location("dor_precheck", SCRIPTS_DIR / "dor_precheck.py")
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


dp = _load_module()


class RepoIndexMixin:
    def setUp(self):
        super().setUp()
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def repo(self, extra_files: dict[str, str] | None = None) -> "dp.RepoIndex":
        for rel, text in (extra_files or {}).items():
            path = self.root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        return dp.RepoIndex(self.root)


class TestScopeHelpers(unittest.TestCase):
    def test_normalize_scope(self):
        self.assertEqual(dp.normalize_scope("../.github/workflows/"), ".github/workflows")
        self.assertEqual(dp.normalize_scope("./src//"), "src")

    def test_directory_boundary_no_substring_collision(self):
        self.assertFalse(dp.scopes_intersect("src/", "src-tauri/"))
        self.assertTrue(dp.scopes_intersect("src/", "src/features/"))
        self.assertEqual(dp.scopes_intersect("src", "src"), True)

    def test_detect_conflicts_pairs(self):
        active = {
            "A": ["src/", "docs/"],
            "B": ["src-tauri/crates/foo/"],
            "C": ["src/features/"],
        }
        conflicts = dp.detect_conflicts(active)
        pairs = {(a, b) for a, b, _ in conflicts}
        self.assertIn(("A", "C"), pairs)
        self.assertFalse(any("B" in p for p in pairs))


class TestFiveChecks(RepoIndexMixin, unittest.TestCase):
    # ---- 1. landing coverage --------------------------------------------
    def test_landing_coverage_pass(self):
        spec = dp.normalize_spec({
            "write_scopes": ["src/", "docs/"],
            "implementation_files": ["src/features/a.ts", "docs/notes.md"],
            "acceptance_criteria": ["AC-01"],
            "ac_files": {"AC-01": ["src/features/a.ts"]},
        })
        r = dp.check_landing_coverage(spec, self.repo())
        self.assertEqual(r.status, dp.PASS, r.reason)

    def test_landing_coverage_fail_outside_scope(self):
        spec = dp.normalize_spec({
            "write_scopes": ["tests/"],
            "implementation_files": ["src/features/a.ts"],
            "acceptance_criteria": ["AC-01"],
            "ac_files": {"AC-01": ["src/features/a.ts"]},
        })
        r = dp.check_landing_coverage(spec, self.repo())
        self.assertEqual(r.status, dp.FAIL)
        self.assertIn("越出", r.reason)

    def test_landing_coverage_fail_unmapped_ac(self):
        spec = dp.normalize_spec({
            "write_scopes": ["src/"],
            "implementation_files": ["src/a.ts"],
            "acceptance_criteria": ["AC-01", "AC-02"],
            "ac_files": {"AC-01": ["src/a.ts"]},
        })
        r = dp.check_landing_coverage(spec, self.repo())
        self.assertEqual(r.status, dp.FAIL)
        self.assertIn("AC-02", r.reason)

    def test_landing_coverage_blocked_when_undeclared(self):
        r = dp.check_landing_coverage(dp.normalize_spec({}), self.repo())
        self.assertEqual(r.status, dp.BLOCKED)

    # ---- 2. dependency existence ----------------------------------------
    def test_dependency_existence_pass(self):
        repo = self.repo({
            "Cargo.toml": '[package]\nname = "maestro-domain"\n',
            "migrations/0001_init.sql": "CREATE TABLE IF NOT EXISTS tasks (id TEXT);\n",
            "contracts/ipc.schema.json": '{"methods": ["system.ping"]}',
        })
        spec = dp.normalize_spec({
            "dependencies": {
                "crates": ["maestro-domain"],
                "db_tables": ["tasks"],
                "ipc_methods": ["system.ping"],
            }
        })
        r = dp.check_dependency_existence(spec, repo)
        self.assertEqual(r.status, dp.PASS, r.reason)

    def test_dependency_existence_fail_missing_crate(self):
        spec = dp.normalize_spec({"dependencies": {"crates": ["crate-does-not-exist"]}})
        r = dp.check_dependency_existence(spec, self.repo())
        self.assertEqual(r.status, dp.FAIL)
        self.assertIn("crate-does-not-exist", r.reason)

    def test_dependency_existence_fail_missing_ipc_method(self):
        repo = self.repo({"contracts/ipc.schema.json": '{"methods": ["system.ping"]}'})
        spec = dp.normalize_spec({"dependencies": {"ipc_methods": ["ghost.method"]}})
        r = dp.check_dependency_existence(spec, repo)
        self.assertEqual(r.status, dp.FAIL)

    # ---- 3. consumer check ----------------------------------------------
    def test_consumer_check_pass_explicit_consumer(self):
        spec = dp.normalize_spec({
            "new_modules": ["src/features/newThing.ts"],
            "consumers": {"src/features/newThing.ts": ["src/app/App.tsx"]},
        })
        r = dp.check_consumer_check(spec, self.repo())
        self.assertEqual(r.status, dp.PASS, r.reason)

    def test_consumer_check_pass_declared_wiring_task(self):
        spec = dp.normalize_spec({
            "new_modules": ["crates/newcrate"],
            "wiring_tasks": ["TASK-X-002"],
            "depends_on": ["TASK-X-002"],
        })
        r = dp.check_consumer_check(spec, self.repo())
        self.assertEqual(r.status, dp.PASS)

    def test_consumer_check_blocked_no_consumer(self):
        repo = self.repo({"src/app/App.tsx": "// nothing imports this module\n"})
        spec = dp.normalize_spec({"new_modules": ["src/features/orphan.ts"]})
        r = dp.check_consumer_check(spec, repo)
        self.assertEqual(r.status, dp.BLOCKED)
        self.assertIn("接线任务", r.reason)

    # ---- 4. client gate reachability ------------------------------------
    def test_client_gate_pass_smoke(self):
        spec = dp.normalize_spec({
            "client_entries": ["CLIENT-TASK-X-001-known"],
            "client_smoke": True,
        })
        r = dp.check_client_gate(spec, self.repo())
        self.assertEqual(r.status, dp.PASS, r.reason)

    def test_client_gate_blocked_unreachable(self):
        spec = dp.normalize_spec({"client_entries": ["CLIENT-TASK-X-999-unreachable"]})
        r = dp.check_client_gate(spec, self.repo())
        self.assertEqual(r.status, dp.BLOCKED)
        self.assertIn("client_regression_smoke", r.reason)

    # ---- 5. environment readiness --------------------------------------
    def test_environment_pass_with_probe(self):
        spec = dp.normalize_spec({})
        spec["_env_probe"] = {"rust_ok": True, "tauri_ok": True, "python_too_old": False}
        r = dp.check_environment(spec, self.repo())
        self.assertEqual(r.status, dp.PASS, r.reason)

    def test_environment_blocked_no_tauri(self):
        spec = dp.normalize_spec({})
        spec["_env_probe"] = {"rust_ok": True, "tauri_ok": False, "python_too_old": False}
        r = dp.check_environment(spec, self.repo())
        self.assertEqual(r.status, dp.BLOCKED)
        self.assertIn("tauri-cli", r.reason)

    # ---- aggregate ------------------------------------------------------
    def test_run_five_checks_returns_all_five(self):
        results = dp.run_five_checks(dp.normalize_spec({}), self.repo())
        self.assertEqual([r.name for r in results], list(dp.CHECK_NAMES))


class TestConflictsCLI(unittest.TestCase):
    def _run(self, *args):
        return subprocess.run(
            [sys.executable, str(SCRIPTS_DIR / "dor_precheck.py"), *args],
            capture_output=True, text=True, cwd=str(REPO_ROOT),
        )

    def test_conflicts_disjoint_exit0(self):
        payload = json.dumps([
            {"task_id": "A", "write_scopes": ["src/"]},
            {"task_id": "B", "write_scopes": ["src-tauri/crates/foo/"]},
        ])
        r = self._run("--conflicts", "--active", payload)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("PASS", r.stdout)

    def test_conflicts_intersect_exit1(self):
        payload = json.dumps([
            {"task_id": "A", "write_scopes": ["src/", "docs/"]},
            {"task_id": "B", "write_scopes": ["src/features/"]},
        ])
        r = self._run("--conflicts", "--active", payload)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("BLOCKED", r.stdout)
        self.assertIn("相交", r.stdout)


class TestReplayCLI(unittest.TestCase):
    def _run(self, *args):
        return subprocess.run(
            [sys.executable, str(SCRIPTS_DIR / "dor_precheck.py"), *args],
            capture_output=True, text=True, cwd=str(REPO_ROOT),
        )

    def test_replay_real_repo_reproducible_count(self):
        pcr_corpus = sorted((REPO_ROOT / "docs").glob("iterations/**/PCR-*.md"))
        if not pcr_corpus:
            self.skipTest(
                "PCR corpus archived 2026-12-26 (docs/iterations/** removed from "
                "the work tree; conclusions in docs/54, originals in git history)"
            )
        r = self._run("--replay", "--dry-run")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("REPLAY", r.stdout)
        payload = json.loads(r.stdout.split("REPLAY ", 1)[1].splitlines()[0])
        self.assertGreater(payload["pcr_criteria_total"], 0)
        self.assertGreaterEqual(payload["pcr_criteria_reproduced"], 20)
        self.assertLessEqual(payload["pcr_criteria_reproduced"], payload["pcr_criteria_total"])

    def test_compute_replay_sample(self):
        repo = dp.RepoIndex(REPO_ROOT)
        tasks = [{
            "task_id": "TASK-Z9.9-001",
            "status": "completed",
            "write_scopes": ["tests/"],
            "acceptance_criteria_items": ["AC-01"],
            "implementation_files": ["src/feature.ts"],
            "ac_files": {},
        }]
        pcr = {"TASK-Z9.9-001": [("PCR-001-sample", {"landing_coverage"})]}
        report = dp.compute_replay(tasks, pcr, repo)
        self.assertEqual(report["pcr_criteria_total"], 1)
        self.assertEqual(report["pcr_criteria_reproduced"], 1)
        self.assertEqual(report["details"][0]["reproduced_by"], ["landing_coverage"])


class TestRealTaskStructured(unittest.TestCase):
    def test_real_completed_task_no_crash_structured(self):
        if not (REPO_ROOT / "docs/tasks/tasks.yaml").is_file():
            self.skipTest(
                "task registry docs/tasks/tasks.yaml retired 2026-12-26 "
                f"(recover: git show {DOCS_RESET_TAG}:docs/tasks/tasks.yaml)"
            )
        from pathlib import Path as _P
        spec = importlib.util.spec_from_file_location("dor_precheck_rt", SCRIPTS_DIR / "dor_precheck.py")
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        task = mod.load_task_from_catalog("TASK-I1.1-001", _P(mod.DEFAULT_TASKS_YAML))
        canonical = mod.spec_from_tasks_yaml(task)
        results = mod.run_five_checks(canonical, mod.RepoIndex(mod.ROOT))
        with tempfile.TemporaryDirectory() as d:
            payload = {"task_id": canonical["task_id"], "tier": canonical["tier"],
                       "checks": [r.as_dict() for r in results]}
            out = _P(d) / "result.json"
            out.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
            loaded = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(loaded["task_id"], "TASK-I1.1-001")
        self.assertEqual(len(loaded["checks"]), 5)
        for check in loaded["checks"]:
            self.assertIn(check["status"], (dp.PASS, dp.FAIL, dp.BLOCKED))
            self.assertTrue(check["reason"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
