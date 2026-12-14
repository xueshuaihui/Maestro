"""P-001 acceptance tests for scripts/state_append.py (PROC-001 section 4.2 / 9).

Run locally, no network, no side effects:
    python3 -m unittest tests/test_state_events.py -v
"""
from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "state_append.py"
SCHEMA_PATH = ROOT / ".maestro" / "schemas" / "task-state-event.schema.json"

_spec = importlib.util.spec_from_file_location("state_append", SCRIPT)
sa = importlib.util.module_from_spec(_spec)
assert _spec.loader is not None
_spec.loader.exec_module(sa)

# PROC-001 section 4.2 claim example, verbatim field names, with base_sha
# replaced by a real local commit (cf42e209) so the writer's git-known-commit
# invariant passes. All other values mirror the section 4.2 example.
#
# NOTE ON THE §3.1 / §4.2 CONFLICT:
#   §3.1 invariant 1 says "claim 为偶数序号起点" (claim starts on an even seq),
#   but §4.2's concrete claim example and §2's flow (0001-claim.json) use seq=1.
#   P-001 follows the concrete §4.2 example: claim seq=1, then increment.
#   state_append.py enforces this; the acceptance test below pins the choice.
CLAIM_EVENT = {
    "schema_version": 2,
    "op": "claim",
    "seq": 1,
    "task_id": "TASK-I1.1-008",
    "claim_id": "claim-i1.1-008-a-1",
    "claim_epoch": 1,
    "owner_machine": "dev-machine-a",
    "worktree_id": "wt-a-2",
    "base_sha": "cf42e209",
    "tier": "A",
    "tier_reason": "write_scopes touches migrations/ and contracts/",
    "task_spec_sha256": "0a60583634bce1b1d75e3f3cc67b0af77df3b0651503ffd2bec03bf3d4cffbbc",
    "plan": {
        "verification_matrix": ["CR", "automated", "real_client_operation"],
        "client_validation": {"scenarios": ["CLIENT-TASK-I1.1-008-01"]},
    },
    "dor_selfcheck": {"verdict": "PASS", "digest": "d" * 64, "conflicts": []},
    "claimed_at_utc": "2026-12-14T02:00:00Z",
}


class StateEventTests(unittest.TestCase):
    """Local, side-effect-free tests for the P-001 event writer."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.state_dir = Path(self._tmp.name) / "state"
        self.validator = sa.load_validator()

    def tearDown(self) -> None:
        self.tmp_cleanup()

    def tmp_cleanup(self) -> None:
        self._tmp.cleanup()

    def call(self, *extra: str) -> int:
        """Run append mode against the temp state dir with the §4.2 claim payload."""
        argv = [
            "--task", "TASK-I1.1-008", "--op", "claim", "--seq", "1",
            "--state-dir", str(self.state_dir),
            "--data", json.dumps(CLAIM_EVENT, ensure_ascii=False),
            "--dry-run",
        ]
        argv.extend(extra)
        return sa.main(argv)

    def capture(self, *extra: str) -> tuple[int, str]:
        buf = StringIO()
        with redirect_stdout(buf):
            rc = self.call(*extra)
        return rc, buf.getvalue()

    def capture_err(self, argv: list[str]) -> tuple[int, str]:
        """main() maps validation errors to exit code 2 with stderr message."""
        buf = StringIO()
        with redirect_stderr(buf):
            rc = sa.main(argv)
        return rc, buf.getvalue()

    def write_event(self, event: dict) -> Path:
        """Pre-seed an existing event file in the temp state dir."""
        task_dir = self.state_dir / event["task_id"]
        task_dir.mkdir(parents=True, exist_ok=True)
        path = task_dir / f"{event['seq']:04d}-{event['op']}.json"
        path.write_text(json.dumps(event, ensure_ascii=False), encoding="utf-8")
        return path

    # ---- formal acceptance ------------------------------------------------ #
    def test_01_acceptance_claim_dry_run(self):
        """P-001 acceptance: §4.2 claim dry-run for TASK-I1.1-008 validates."""
        rc, out = self.capture()
        self.assertEqual(rc, 0, out)
        emitted = json.loads(out)  # stdout is exactly the JSON that would be written
        sa.validate_schema(emitted, self.validator)
        self.assertEqual(emitted["schema_version"], 2)
        self.assertEqual(emitted["op"], "claim")
        self.assertEqual(emitted["seq"], 1)
        self.assertEqual(emitted["base_sha"], "cf42e209")
        self.assertEqual(emitted["task_id"], "TASK-I1.1-008")
        # dry-run leaves no filesystem side effect
        self.assertFalse((self.state_dir / "TASK-I1.1-008").exists())

    # ---- chain invariants ------------------------------------------------- #
    def test_02_seq_gap_rejected(self):
        self.write_event(CLAIM_EVENT)  # seq 1 present
        rc, err = self.capture_err([
            "--task", "TASK-I1.1-008", "--op", "claim", "--seq", "3",
            "--state-dir", str(self.state_dir),
            "--data", json.dumps(CLAIM_EVENT, ensure_ascii=False), "--dry-run",
        ])
        self.assertEqual(rc, 2)  # validation error exit code
        self.assertIn("seq jump", err)

    def test_03_duplicate_seq_rejected(self):
        self.write_event(CLAIM_EVENT)  # seq 1 present
        rc, err = self.capture_err([
            "--task", "TASK-I1.1-008", "--op", "claim", "--seq", "1",
            "--state-dir", str(self.state_dir),
            "--data", json.dumps(CLAIM_EVENT, ensure_ascii=False), "--dry-run",
        ])
        self.assertEqual(rc, 2)
        self.assertIn("duplicate seq", err)

    def test_04_claim_epoch_not_increasing_rejected(self):
        # takeover is an epoch+1 follow-up (PROC-001 section 14) at the next seq;
        # reusing the prior epoch must be rejected.
        self.write_event(CLAIM_EVENT)  # claim epoch 1
        takeover = {**CLAIM_EVENT, "op": "takeover", "seq": 2, "claim_epoch": 1,
                    "reason": "reuse epoch must fail"}
        argv = [
            "--task", "TASK-I1.1-008", "--op", "takeover", "--seq", "2",
            "--state-dir", str(self.state_dir),
            "--data", json.dumps(takeover, ensure_ascii=False), "--dry-run",
        ]
        rc, err = self.capture_err(argv)
        self.assertEqual(rc, 2)
        self.assertIn("claim_epoch", err)

    # ---- schema behaviour ------------------------------------------------- #
    def test_05_complete_missing_merge_commit_sha_rejected(self):
        complete = {
            **CLAIM_EVENT, "op": "complete", "seq": 2,
            "verified_head_sha": "d" * 40, "gate_ref": "evidence/gate.json",
        }  # deliberately no merge_commit_sha
        schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
        errors = list(Draft202012Validator(schema).iter_errors(complete))
        self.assertTrue(
            any("merge_commit_sha" in err.message for err in errors),
            msg=f"expected missing merge_commit_sha error, got: {[e.message for e in errors]}",
        )

    def test_06_schema_tolerates_extra_fields_but_requires_mandatory(self):
        with_extra = {**CLAIM_EVENT, "ledger_note": "legacy note", "projection_version": 2}
        sa.validate_schema(with_extra, self.validator)  # extra fields are tolerated
        missing = {k: v for k, v in CLAIM_EVENT.items() if k != "claim_id"}
        with self.assertRaises(sa.EventValidationError):
            sa.validate_schema(missing, self.validator)


if __name__ == "__main__":
    unittest.main()
