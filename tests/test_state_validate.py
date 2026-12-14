#!/usr/bin/env python3
"""unittest coverage for scripts/state_validate.py (P-006).

Every case uses tempfile and a local throwaway git repo where needed; no
network access and no writes to the real repository.
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "state_validate", ROOT / "scripts" / "state_validate.py"
)
assert SPEC and SPEC.loader
MODULE = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = MODULE
SPEC.loader.exec_module(MODULE)

TASK = "TASK-DEMO"
CLAIM_ID = "claim-demo-a-1"


def valid_event(task: str = TASK, seq: int = 1, op: str = "claim", epoch: int = 1, **extra):
    event = {
        "schema_version": 2,
        "op": op,
        "seq": seq,
        "task_id": task,
        "claim_id": CLAIM_ID,
        "claim_epoch": epoch,
        "owner_machine": "dev-machine-a",
        "worktree_id": "wt-a-1",
        "base_sha": "abc1234",
        "tier": "B",
        "tier_reason": "test fixture",
        "task_spec_sha256": "0" * 64,
        "plan": {},
        "dor_selfcheck": {},
        "claimed_at_utc": "2026-12-15T00:00:00Z",
    }
    if op == "complete":
        event.update(
            {
                "merge_commit_sha": "deadbeef",
                "verified_head_sha": "cafebabe",
                "gate_ref": "gate:test",
            }
        )
    event.update(extra)
    return event


def ledger_text(task: str = TASK, claim_id: str = CLAIM_ID, epoch: int = 1, status: str = "claimed"):
    return (
        "# migration ledger\n\n"
        "| 工位 | 任务 | claim_id | epoch | owner | base_sha | tier | 状态 |\n"
        "|---|---|---|---|---|---|---|---|\n"
        f"| wt-a-1 | {task} | {claim_id} | {epoch} | dev-machine-a | abc1234 | B | {status} |\n"
    )


class StateValidateTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmp.name)
        self.state_dir = self.tmp / "docs" / "tasks" / "state"
        self.ledger = self.tmp / "docs" / "iterations" / "PROC-001-migration-ledger.md"
        self.state_dir.mkdir(parents=True, exist_ok=True)
        self.ledger.parent.mkdir(parents=True, exist_ok=True)
        self.ledger.write_text("# migration ledger\n", encoding="utf-8")
        self.env_patch = mock.patch.dict(os.environ, {"GITHUB_BASE_REF": ""})
        self.env_patch.start()

    def tearDown(self):
        self.env_patch.stop()
        self._tmp.cleanup()

    # ---------------- helpers ----------------
    def git(self, *args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["git", "-C", str(self.tmp), *args],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            check=check,
        )

    def init_repo(self):
        (self.tmp / "src").mkdir(parents=True, exist_ok=True)
        (self.tmp / "src" / "app.py").write_text("print('v1')\n", encoding="utf-8")
        (self.state_dir / ".gitkeep").write_text("", encoding="utf-8")
        self.git("init", "-q")
        self.git("add", "-A")
        self.git(
            "-c", "user.email=test@example.com",
            "-c", "user.name=state-validate-test",
            "commit", "-qm", "init",
        )

    def clear_state(self):
        for path in sorted(self.state_dir.glob("TASK-*/*.json"), reverse=True):
            path.unlink()

    def write_event(
        self,
        task: str,
        file_seq: int,
        op: str,
        epoch: int = 1,
        event_seq: int | None = None,
        **extra,
    ) -> Path:
        directory = self.state_dir / task
        directory.mkdir(parents=True, exist_ok=True)
        data = valid_event(
            task=task, seq=event_seq if event_seq is not None else file_seq,
            op=op, epoch=epoch, **extra,
        )
        path = directory / f"{file_seq:04d}-{op}.json"
        path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        return path

    def run_json(self, *extra: str):
        output = io.StringIO()
        argv = [
            "--json",
            "--state-dir", str(self.state_dir),
            "--ledger", str(self.ledger),
            "--repo-root", str(self.tmp),
            *extra,
        ]
        with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
            code = MODULE.main(argv)
        return code, json.loads(output.getvalue())

    # ---------------- tests ----------------
    def test_empty_state_dir_passes_in_shadow_mode(self):
        code, payload = self.run_json()
        self.assertEqual(code, 0)
        self.assertEqual(payload["status"], "PASS")
        self.assertEqual(payload["mode"], "shadow")
        self.assertIn("shadow mode, no events", payload["message"])
        self.assertEqual(payload["events_count"], 0)
        self.assertEqual(payload["problems"], [])

    def test_valid_event_sequence_passes(self):
        self.write_event(TASK, 1, "claim", epoch=1)
        self.write_event(TASK, 2, "pcr", epoch=1)
        self.ledger.write_text(ledger_text(), encoding="utf-8")
        code, payload = self.run_json()
        self.assertEqual(code, 0, payload)
        self.assertEqual(payload["status"], "PASS")
        self.assertEqual(payload["mode"], "event")
        self.assertEqual(payload["events_count"], 2)
        self.assertEqual(payload["problems"], [])

    def test_gap_duplicate_and_epoch_regression_fail(self):
        with self.subTest("sequence gap"):
            self.clear_state()
            self.ledger.write_text(ledger_text(), encoding="utf-8")
            self.write_event(TASK, 1, "claim", epoch=1)
            self.write_event(TASK, 3, "pcr", epoch=1)
            code, payload = self.run_json()
            self.assertEqual(code, 1)
            self.assertEqual(payload["status"], "FAIL")
            self.assertTrue(any("gaps" in p for p in payload["problems"]), payload)

        with self.subTest("duplicate seq"):
            self.clear_state()
            self.ledger.write_text(ledger_text(), encoding="utf-8")
            self.write_event(TASK, 1, "claim", epoch=1)
            self.write_event(TASK, 2, "pcr", epoch=1, event_seq=1)
            code, payload = self.run_json()
            self.assertEqual(code, 1)
            self.assertTrue(any("duplicate seq" in p for p in payload["problems"]), payload)

        with self.subTest("claim_epoch regression"):
            self.clear_state()
            self.ledger.write_text(ledger_text(epoch=1), encoding="utf-8")
            self.write_event(TASK, 1, "claim", epoch=2)
            self.write_event(TASK, 2, "takeover", epoch=1)
            code, payload = self.run_json()
            self.assertEqual(code, 1)
            self.assertTrue(any("claim_epoch" in p for p in payload["problems"]), payload)

    def test_schema_violation_fails(self):
        self.write_event(TASK, 1, "claim", claim_id=None)
        self.ledger.write_text(ledger_text(), encoding="utf-8")
        code, payload = self.run_json()
        self.assertEqual(code, 1)
        self.assertTrue(any(": schema:" in p for p in payload["problems"]), payload)

    def test_changes_only_ledger_passes(self):
        self.init_repo()
        self.ledger.write_text(ledger_text(), encoding="utf-8")
        code, payload = self.run_json("--changes-only")
        self.assertEqual(code, 0, payload)
        self.assertTrue(payload["changes_only"]["state_only"])
        self.assertIn(
            "docs/iterations/PROC-001-migration-ledger.md",
            payload["changes_only"]["changed_paths"],
        )

    def test_changes_only_src_fails_and_asks_for_full_jobs(self):
        self.init_repo()
        (self.tmp / "src" / "app.py").write_text("print('v2')\n", encoding="utf-8")
        code, payload = self.run_json("--changes-only")
        self.assertEqual(code, 1)
        self.assertFalse(payload["changes_only"]["state_only"])
        self.assertTrue(any("run full jobs" in p for p in payload["problems"]), payload)

    def test_json_structure(self):
        code, payload = self.run_json()
        self.assertEqual(code, 0)
        for key in (
            "status", "exit_code", "mode", "message", "events_count",
            "problems", "checks", "changes_only", "state_dir", "ledger",
        ):
            self.assertIn(key, payload)
        self.assertIsInstance(payload["problems"], list)
        self.assertIsInstance(payload["checks"], dict)
        self.assertIsInstance(payload["changes_only"], dict)
        self.assertFalse(payload["changes_only"]["requested"])

    def test_missing_ledger_is_io_error(self):
        self.ledger.unlink()
        code, payload = self.run_json()
        self.assertEqual(code, 3)
        self.assertEqual(payload["status"], "ERROR")

    def test_unknown_flag_exits_two(self):
        with contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit) as caught:
                MODULE.main(["--definitely-not-a-flag"])
        self.assertEqual(caught.exception.code, 2)


if __name__ == "__main__":
    unittest.main(verbosity=2)
