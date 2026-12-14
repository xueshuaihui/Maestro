"""P-010 acceptance tests for scripts/velocity_report.py (PROC-001 §5 / §8 / §9).

Local-only, no network, no side effects outside tempfile:
    python3 -m unittest tests/test_velocity_report.py -v

Every test builds a throwaway git repository with deterministic commit dates
plus a synthetic claim/pcr/complete event chain, then invokes ``main()``
in-process. Nothing touches the real repository history.
"""
from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "velocity_report.py"

_spec = importlib.util.spec_from_file_location("velocity_report", SCRIPT)
vr = importlib.util.module_from_spec(_spec)
assert _spec.loader is not None
_spec.loader.exec_module(vr)

EXPECTED_KEYS = {key for key, _name, _unit in vr.METRIC_SPECS}
NA = vr.NA

# (committer/author ISO date, subject)
COMMITS = (
    ("2026-12-01T09:00:00Z", "feat: initial"),
    ("2026-12-01T10:00:00Z", "feat(proc-001): implement A"),
    ("2026-12-01T11:30:00Z", "fix: repair A"),
    ("2026-12-02T09:00:00Z", "Merge pull request #12 from x/feature/A"),
    ("2026-12-02T09:30:00Z", "feat(proc-001): implement B"),
    ("2026-12-02T10:00:00Z", "fix: repair B"),
    ("2026-12-02T11:00:00Z", "Merge pull request #13 from x/feature/B"),
)

SINCE = "2026-12-01"
UNTIL = "2026-12-02"


def git(root: Path, *args: str, env_extra: dict[str, str] | None = None) -> str:
    env = os.environ.copy()
    if env_extra:
        env.update(env_extra)
    result = subprocess.run(
        ["git", "-C", str(root), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=env,
        check=True,
    )
    return result.stdout.decode("utf-8", "replace")


class VelocityReportTests(unittest.TestCase):
    """Eleven-metric report over a synthetic git + event-chain fixture."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.base = Path(self._tmp.name)
        self.repo = self.base / "repo"
        self.repo.mkdir()
        self.state = self.base / "state"
        self._build_repo()
        self._build_events()

    def tearDown(self) -> None:
        self._tmp.cleanup()

    # ------------------------------------------------------------------ #
    # fixtures
    # ------------------------------------------------------------------ #
    def _build_repo(self) -> None:
        git(self.repo, "init", "-q")
        git(self.repo, "config", "user.email", "test@example.invalid")
        git(self.repo, "config", "user.name", "P-010 Test")
        for when, subject in COMMITS:
            git(
                self.repo,
                "commit",
                "--allow-empty",
                "-q",
                "-m",
                subject,
                env_extra={"GIT_AUTHOR_DATE": when, "GIT_COMMITTER_DATE": when},
            )

    def _write_event(self, task: str, seq: int, op: str, when: str, **extra: object) -> None:
        task_dir = self.state / task
        task_dir.mkdir(parents=True, exist_ok=True)
        event: dict[str, object] = {
            "schema_version": 2,
            "op": op,
            "seq": seq,
            "task_id": task,
            "claim_id": f"{task}-claim",
            "claim_epoch": 1,
            "owner_machine": "test-machine",
            "base_sha": "0" * 40,
            "tier": "C",
            "tier_reason": "P-010 fixture",
            "task_spec_sha256": "0" * 64,
            "plan": {},
            "dor_selfcheck": {},
            # The schema field name is claimed_at_utc for every event; the
            # reader also accepts completed_at_utc on complete events.
            "claimed_at_utc": when,
        }
        event.update(extra)
        (task_dir / f"{seq:04d}-{op}.json").write_text(
            json.dumps(event, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )

    def _build_events(self) -> None:
        self._write_event("TASK-A", 1, "claim", "2026-12-01T08:00:00Z")
        self._write_event("TASK-A", 2, "pcr", "2026-12-01T08:30:00Z")
        self._write_event(
            "TASK-A", 3, "complete", "2026-12-01T12:00:00Z",
            completed_at_utc="2026-12-01T12:00:00Z",
            merge_commit_sha="1" * 40,
            verified_head_sha="2" * 40,
            gate_ref="evidence/gate.json",
            session="session-a",
        )
        self._write_event("TASK-B", 1, "claim", "2026-12-02T08:30:00Z")
        self._write_event(
            "TASK-B", 2, "complete", "2026-12-02T10:30:00Z",
            completed_at_utc="2026-12-02T10:30:00Z",
            merge_commit_sha="3" * 40,
            verified_head_sha="4" * 40,
            gate_ref="evidence/gate.json",
            session="session-b",
        )

    def run_cli(self, *args: str) -> tuple[int, str, str]:
        stdout, stderr = StringIO(), StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            rc = vr.main(list(args))
        return rc, stdout.getvalue(), stderr.getvalue()

    def report(self, *extra: str) -> dict[str, object]:
        args = [
            "--since", SINCE, "--until", UNTIL, "--json",
            "--repo-root", str(self.repo), "--state-dir", str(self.state),
            *extra,
        ]
        rc, out, err = self.run_cli(*args)
        self.assertEqual(rc, 0, f"stderr={err}")
        return json.loads(out)

    def metric(self, key: str, *, report: dict[str, object] | None = None) -> object:
        data = report if report is not None else self.report()
        for item in data["metrics"]:  # type: ignore[index]
            if item["key"] == key:
                return item["value"]
        self.fail(f"missing metric {key}")

    # ------------------------------------------------------------------ #
    # §8 computed metrics
    # ------------------------------------------------------------------ #
    def test_lead_time_p50_from_event_chain(self) -> None:
        # claim→complete = 4h (A) and 2h (B) => p50 = 3h.
        self.assertEqual(self.metric("lead_time_p50"), 3.0)

    def test_pr_rework_throughput_pcr_from_git_and_events(self) -> None:
        data = self.report()
        self.assertEqual(self.metric("pr_per_task", report=data), 1.0)  # 2 merges / 2 tasks
        self.assertEqual(self.metric("rework_commits", report=data), 1.0)  # 2 fix / 2 tasks
        self.assertEqual(self.metric("throughput", report=data), 1.0)     # 2 tasks / ~2 days
        self.assertEqual(self.metric("pcr_per_task", report=data), 0.5)   # 1 pcr / 2 tasks

    def test_idle_gap_detects_more_than_two_hours_without_commits(self) -> None:
        # 2026-12-01 11:30Z → 2026-12-02 09:00Z is a 21.5h gap; no others >2h.
        self.assertEqual(self.metric("idle_gaps"), [21.5])

    def test_stale_branches_counts_merged_remote_branches(self) -> None:
        git(self.repo, "update-ref", "refs/remotes/origin/feature/old", "HEAD")
        git(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        value = self.metric("stale_branches")
        self.assertEqual(value, 1)  # origin/main excluded

    # ------------------------------------------------------------------ #
    # JSON contract / fallback / CLI
    # ------------------------------------------------------------------ #
    def test_json_contains_all_eleven_metrics_with_required_fields(self) -> None:
        data = self.report()
        items = data["metrics"]
        self.assertIsInstance(items, list)
        self.assertEqual({item["key"] for item in items}, EXPECTED_KEYS)
        self.assertEqual(len(items), len(vr.METRIC_SPECS))
        for item in items:
            self.assertEqual(set(item), {"key", "name", "value", "unit", "source"})
            for field in ("name", "unit", "source"):
                self.assertTrue(str(item[field]).strip(), f"empty {field} in {item['key']}")
        self.assertEqual(data["window"]["preset"], "custom")
        self.assertEqual(data["schema_version"], 1)

    def test_empty_state_dir_degrades_without_crash(self) -> None:
        empty_state = self.base / "empty-state"
        empty_state.mkdir()
        rc, out, err = self.run_cli(
            "--since", SINCE, "--until", UNTIL, "--json",
            "--repo-root", str(self.repo), "--state-dir", str(empty_state),
        )
        self.assertEqual(rc, 0, f"stderr={err}")
        data = json.loads(out)
        self.assertEqual({item["key"] for item in data["metrics"]}, EXPECTED_KEYS)
        self.assertEqual(self.metric("lead_time_p50", report=data), NA)
        self.assertEqual(self.metric("pcr_per_task", report=data), NA)
        self.assertEqual(self.metric("build_wait_ratio", report=data), NA)
        # git-derived metrics still work in the shadow period.
        self.assertEqual(self.metric("idle_gaps", report=data), [21.5])

    def test_missing_state_dir_is_not_an_error(self) -> None:
        missing = self.base / "does-not-exist"
        rc, out, err = self.run_cli(
            "--since", SINCE, "--until", UNTIL, "--json",
            "--repo-root", str(self.repo), "--state-dir", str(missing),
        )
        self.assertEqual(rc, 0, f"stderr={err}")
        self.assertEqual(self.metric("lead_time_p50", report=json.loads(out)), NA)

    def test_gate_json_supplies_review_rounds_and_build_wait(self) -> None:
        gate = self.base / "gate.json"
        gate.write_text(
            json.dumps({
                "gates": [{"method": "code_review", "round": 2}],
                "build_wait_minutes": 30,
                "total_work_minutes": 100,
                "main_red_light_minutes": 5,
            }),
            encoding="utf-8",
        )
        data = self.report("--gate", str(gate))
        self.assertEqual(self.metric("review_rounds", report=data), 2.0)
        self.assertEqual(self.metric("build_wait_ratio", report=data), 30.0)
        self.assertEqual(self.metric("main_red_light", report=data), 5.0)

    def test_human_table_lists_every_metric_name(self) -> None:
        rc, out, err = self.run_cli(
            "--since", SINCE, "--until", UNTIL,
            "--repo-root", str(self.repo), "--state-dir", str(self.state),
        )
        self.assertEqual(rc, 0, f"stderr={err}")
        for _key, name, _unit in vr.METRIC_SPECS:
            self.assertIn(name, out)

    def test_out_writes_and_dry_run_does_not(self) -> None:
        out_path = self.base / "report.json"
        args = (
            "--since", SINCE, "--until", UNTIL, "--json",
            "--repo-root", str(self.repo), "--state-dir", str(self.state),
            "--out", str(out_path),
        )
        rc, _out, err = self.run_cli(*args, "--dry-run")
        self.assertEqual(rc, 0, f"stderr={err}")
        self.assertFalse(out_path.exists())
        rc, _out, err = self.run_cli(*args)
        self.assertEqual(rc, 0, f"stderr={err}")
        self.assertTrue(out_path.exists())
        self.assertEqual({item["key"] for item in json.loads(out_path.read_text())["metrics"]}, EXPECTED_KEYS)

    def test_argument_errors_exit_two(self) -> None:
        base = ("--json", "--repo-root", str(self.repo), "--state-dir", str(self.state))
        rc, _out, _err = self.run_cli(*base, "--since", "not-a-date")
        self.assertEqual(rc, 2)
        rc, _out, _err = self.run_cli(*base, "--week", "--since", SINCE)
        self.assertEqual(rc, 2)
        rc, _out, _err = self.run_cli(*base, "--since", UNTIL, "--until", SINCE)
        self.assertEqual(rc, 2)


if __name__ == "__main__":
    unittest.main()
