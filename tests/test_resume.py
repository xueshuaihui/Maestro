"""P-012 acceptance tests for scripts/resume.py (PROC-001 sections 7/9/10, Guide §14).

Local only: minimal ledger + fake repository probe are built in tempfile, all
git/gh calls are injected through a FakeRunner. No real network, no writes to
the repository, no side effects::

    python3 -m unittest tests/test_resume.py -v
"""
from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "resume.py"

_spec = importlib.util.spec_from_file_location("resume", SCRIPT)
resume = importlib.util.module_from_spec(_spec)
assert _spec.loader is not None
_spec.loader.exec_module(resume)

BRANCH_101 = "feature/P-101/claim-P-101-a-1"
OPEN_PR = {"status": "open", "number": 501, "url": "https://github.com/x/pr/501",
           "note": "gh pr list 命中开放 PR"}
UNCERTAIN_PR = {"status": "uncertain", "number": None, "url": None,
                "note": "gh 不可用/未认证/网络失败，需人工查 PR（command not found: gh）"}
NO_PR = {"status": "none", "number": None, "url": None, "note": "无开放 PR"}


class FakeRunner(resume.CommandRunner):
    """Deterministic repository probe; every method is overridden (no subprocess)."""

    def __init__(self, *, branches=None, worktrees=None, prs=None, ancestors=None,
                 git_ok=True):
        super().__init__(Path("/fake"))
        self._branches = list(branches or [])
        self._worktrees = list(worktrees or [])
        self._prs = dict(prs or {})
        self._ancestors = dict(ancestors or {})
        self._git_ok = git_ok

    def is_git_repo(self):
        return self._git_ok

    def list_branches(self):
        return list(self._branches)

    def list_worktree_branches(self):
        return list(self._worktrees)

    def is_ancestor(self, sha):
        return self._ancestors.get(sha, False)

    def pr_open(self, branch):
        return self._prs.get(branch, dict(NO_PR))


LEDGER = """# PROC-001 迁移账本（fixture）

## 4. 工位状态（workstations=2）

| 工位 | 任务 | claim_id | epoch | owner | base_sha | tier | 状态 |
|---|---|---|---|---|---|---|---|
| wt-a-1 | P-101 | claim-P-101-a-1 | 1 | dev-machine-a | deadbeef | B | claimed |
| wt-a-2 | P-102 | claim-P-102-a-1 | 2 | dev-machine-a | cafebabe | C | completed |

## 5. P 任务事务链

| ID | 任务 | 级别 | 依赖 | claim_id | epoch | Head SHA | Merge SHA | gate | 状态 |
|---|---|---|---|---|---|---|---|---|---|
| P-101 | resume smoke task | B | — | claim-P-101-a-1 | 1 | aaaa1111 | cccc3333 | — | claimed |
| P-102 | done task | C | — | claim-P-102-a-1 | 2 | bbbb2222 | dddd4444 | CR PASS + real_client_smoke PASS | completed |

### P-101 claim 明细

- claim_id: `claim-P-101-a-1`；epoch: 1；owner: dev-machine-a；worktree_id: wt-a-1；tier: B。
- base_sha: `deadbeef`；approval_ref: maintainer。
- write_scopes: `scripts/resume.py`（新增）、`tests/test_resume.py`（新增）。

### P-001 claim 明细（历史证据示例）

- 证据备份 /tmp/maestro-P-001-evidence-backup/ 。
"""


class ResumeTestBase(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.repo = Path(self._tmp.name)
        self.ledger = self.repo / "ledger.md"
        self.ledger.write_text(LEDGER, encoding="utf-8")

    def snapshot(self, runner=None, task=None):
        return resume.build_snapshot(self.ledger, self.repo, runner=runner, task_filter=task)

    def run_main(self, argv, runner=None):
        out, err = StringIO(), StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = resume.main(argv, _runner=runner)
        return code, out.getvalue(), err.getvalue()

    def cli(self, *extra, runner=None):
        return self.run_main(
            ["--ledger", str(self.ledger), "--repo", str(self.repo), *extra],
            runner=runner,
        )


class TestParsing(ResumeTestBase):
    def test_unfinished_claim_fields(self):
        claims = resume.parse_ledger(LEDGER)
        self.assertEqual(set(claims), {"P-101", "P-102"})
        c = claims["P-101"]
        self.assertEqual(c["claim_id"], "claim-P-101-a-1")
        self.assertEqual(c["epoch"], 1)
        self.assertEqual(c["owner"], "dev-machine-a")
        self.assertEqual(c["base_sha"], "deadbeef")
        self.assertEqual(c["tier"], "B")
        self.assertEqual(c["worktree_id"], "wt-a-1")
        self.assertEqual(c["merge_sha"], "cccc3333")
        self.assertEqual(c["write_scopes"],
                         ["scripts/resume.py", "tests/test_resume.py"])

    def test_completed_task_excluded_from_unfinished(self):
        claims = resume.parse_ledger(LEDGER)
        self.assertFalse(resume.is_unfinished(claims["P-102"]))
        self.assertTrue(resume.is_unfinished(claims["P-101"]))
        snap = self.snapshot(runner=FakeRunner())
        self.assertEqual([t["task_id"] for t in snap["tasks"]], ["P-101"])
        self.assertEqual(snap["summary"]["total_claims"], 2)
        self.assertEqual(snap["summary"]["unfinished_claims"], 1)

    def test_missing_transaction_table_is_usage_error(self):
        self.ledger.write_text("# no tables here\n", encoding="utf-8")
        with self.assertRaises(resume.UsageError):
            self.snapshot(runner=FakeRunner())


class TestTriage(ResumeTestBase):
    def test_branch_and_open_pr_continue(self):
        runner = FakeRunner(
            branches=[BRANCH_101], worktrees=[BRANCH_101],
            prs={BRANCH_101: dict(OPEN_PR)},
            ancestors={"cccc3333": False},
        )
        task = self.snapshot(runner=runner)["tasks"][0]
        self.assertEqual(task["recommendation"], "continue_pr")
        self.assertTrue(task["branch"]["worktree"])
        self.assertIn("#501", " ".join(task["reasons"]))

    def test_merged_but_not_complete_supplement(self):
        runner = FakeRunner(ancestors={"cccc3333": True})
        task = self.snapshot(runner=runner)["tasks"][0]
        self.assertEqual(task["recommendation"], "supplement_complete")
        self.assertTrue(task["merge"]["in_main"])
        self.assertIn("补写 complete", " ".join(task["reasons"]))

    def test_no_branch_takeover_with_next_epoch(self):
        runner = FakeRunner(branches=[], ancestors={"cccc3333": False})
        task = self.snapshot(runner=runner)["tasks"][0]
        self.assertEqual(task["recommendation"], "takeover")
        self.assertEqual(task["next_epoch"], 2)
        reasons = " ".join(task["reasons"])
        self.assertIn("epoch+1", reasons)
        self.assertIn("维护者批准", reasons)

    def test_branch_without_pr_takeover(self):
        runner = FakeRunner(branches=[BRANCH_101], prs={BRANCH_101: dict(NO_PR)},
                            ancestors={"cccc3333": False})
        task = self.snapshot(runner=runner)["tasks"][0]
        self.assertEqual(task["recommendation"], "takeover")
        self.assertEqual(task["next_epoch"], 2)

    def test_epoch_fence_present(self):
        snap = self.snapshot(runner=FakeRunner())
        self.assertIn("旧 epoch", snap["epoch_fence"])
        self.assertIn("push / PR / merge 一律拒绝", snap["epoch_fence"])
        self.assertIn("epoch+1", snap["epoch_fence"])

    def test_gh_unavailable_degrades_without_crash(self):
        runner = FakeRunner(branches=[BRANCH_101], prs={BRANCH_101: dict(UNCERTAIN_PR)},
                            ancestors={"cccc3333": False})
        code, out, _ = self.cli("--json", runner=runner)
        self.assertEqual(code, 0)
        snap = json.loads(out)
        self.assertEqual(snap["tasks"][0]["pr"]["status"], "uncertain")
        self.assertEqual(snap["tasks"][0]["recommendation"], "continue_pr")
        self.assertEqual(snap["summary"]["uncertain"], ["P-101"])
        self.assertIn("需人工查 PR", " ".join(snap["tasks"][0]["reasons"]))


class TestCLI(ResumeTestBase):
    def test_json_structure_complete(self):
        runner = FakeRunner(branches=[BRANCH_101], prs={BRANCH_101: dict(OPEN_PR)},
                            ancestors={"cccc3333": False})
        code, out, err = self.cli("--json", "--dry-run", runner=runner)
        self.assertEqual(code, 0, err)
        snap = json.loads(out)
        for key in ("schema_version", "generated_at_utc", "ledger", "repo", "read_only",
                    "epoch_fence", "summary", "tasks"):
            self.assertIn(key, snap)
        self.assertTrue(snap["read_only"])
        self.assertEqual(snap["schema_version"], 1)
        self.assertEqual(set(snap["summary"]["by_recommendation"]), {"continue_pr"})
        task = snap["tasks"][0]
        for key in ("claim", "branch", "pr", "merge", "evidence",
                    "recommendation", "reasons", "next_epoch"):
            self.assertIn(key, task)
        for key in ("claim_id", "epoch", "owner", "base_sha", "write_scopes",
                    "tier", "worktree_id"):
            self.assertIn(key, task["claim"])

    def test_text_output_has_fence(self):
        code, out, _ = self.cli("--dry-run", runner=FakeRunner())
        self.assertEqual(code, 0)
        self.assertIn("EPOCH FENCE", out)
        self.assertIn("旧 epoch", out)
        self.assertIn("dry-run", out)

    def test_task_filter(self):
        runner = FakeRunner()
        code, out, _ = self.cli("--json", "--task", "P-102", runner=runner)
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out)["tasks"], [])
        code, _, err = self.cli("--json", "--task", "P-999", runner=runner)
        self.assertEqual(code, 2)
        self.assertIn("not found", err)

    def test_exit_codes(self):
        code, _, err = self.run_main(
            ["--ledger", str(self.repo / "missing.md"), "--repo", str(self.repo)],
            runner=FakeRunner(),
        )
        self.assertEqual(code, 3)
        self.assertIn("IO ERROR", err)
        code, _, err = self.run_main(
            ["--ledger", str(self.ledger), "--repo", str(self.repo)],
            runner=FakeRunner(git_ok=False),
        )
        self.assertEqual(code, 2)
        self.assertIn("not a git work tree", err)


if __name__ == "__main__":
    unittest.main()
