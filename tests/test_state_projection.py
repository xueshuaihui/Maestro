"""P-002 acceptance tests for scripts/state_project.py (PROC-001 section 9).

Local only, no network, no side effects on the repository (all fixtures live in
tempfile directories)::

    python3 -m unittest tests/test_state_projection.py -v
"""
from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "state_project.py"
TASKS_YAML = ROOT / "docs" / "tasks" / "tasks.yaml"

import sys as _sys
_sys.path.insert(0, str(Path(__file__).resolve().parent))
from _docs_offline import need as _need

# 2026-12-26 documentation reset: the task registry moved out of the work tree with
# docs/tasks/**; the projection runs against it, so the guard goes offline and says so.
_need([TASKS_YAML], "task registry (14 state-projection checks)", 14)

_spec = importlib.util.spec_from_file_location("state_project", SCRIPT)
sp = importlib.util.module_from_spec(_spec)
assert _spec.loader is not None
_spec.loader.exec_module(sp)


def run(argv: list[str]) -> tuple[int, str, str]:
    """Invoke main() with both streams captured; no subprocess, no writes to repo."""
    out, err = StringIO(), StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        code = sp.main(argv)
    return code, out.getvalue(), err.getvalue()


def dump_yaml(path: Path, catalog: dict, *, sort_keys: bool = False, comments: str = "") -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        comments + yaml.safe_dump(
            catalog, allow_unicode=True, sort_keys=sort_keys,
            default_flow_style=False, width=4096,
        ),
        encoding="utf-8",
    )


def event(task_id: str, op: str, seq: int, epoch: int = 1, **extra) -> dict:
    """A schema-shaped event; extra fields mirror state_append.py's claim format."""
    data = {
        "schema_version": 2,
        "op": op,
        "seq": seq,
        "task_id": task_id,
        "claim_id": f"claim-{task_id}-{epoch}",
        "claim_epoch": epoch,
        "owner_machine": "dev-machine-a",
        "base_sha": "cf42e209",
        "tier": "C",
        "tier_reason": "P-002 test fixture",
        "task_spec_sha256": "a" * 64,
        "plan": {},
        "dor_selfcheck": {"verdict": "PASS (fixture)"},
        "claimed_at_utc": f"2026-12-14T02:00:{seq:02d}Z",
    }
    data.update(extra)
    return data


def write_events(state_dir: Path, task_id: str, events: list[dict]) -> None:
    target = state_dir / task_id
    target.mkdir(parents=True, exist_ok=True)
    for item in events:
        (target / f"{item['seq']:04d}-{item['op']}.json").write_text(
            json.dumps(item, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )


def fixture_catalog() -> dict:
    return {
        "catalog_version": "test.1",
        "tasks": [
            {
                "task_id": "TASK-A",
                "title": "alpha",
                "status": "claimed",
                "depends_on": [],
                "claim": {
                    "claim_id": "claim-TASK-A-1", "claim_epoch": 1,
                    "owner_machine": "dev-machine-a",
                },
            },
            {
                "task_id": "TASK-B",
                "title": "beta",
                "status": "claimed",
                "depends_on": ["TASK-A"],
                "claim": {
                    "claim_id": "claim-TASK-B-1", "claim_epoch": 1,
                    "owner_machine": "dev-machine-a",
                },
            },
            {
                "task_id": "TASK-C",
                "title": "gamma",
                "status": "ready_for_refinement",
                "depends_on": ["TASK-A"],
            },
        ],
    }


class ShadowPeriodTests(unittest.TestCase):
    """Formal acceptance: the authoritative 132-task catalog is semantically legal."""

    def test_real_tasks_yaml_passes(self) -> None:
        code, out, err = run(["--check"])
        self.assertEqual(code, 0, f"stdout={out} stderr={err}")
        self.assertIn("PASS", out)
        self.assertIn("132", out)
        self.assertEqual(err, "")

    def test_check_never_writes(self) -> None:
        before = TASKS_YAML.read_bytes()
        run(["--check"])
        self.assertEqual(TASKS_YAML.read_bytes(), before)

    def test_illegal_status_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            catalog = yaml.safe_load(TASKS_YAML.read_text(encoding="utf-8"))
            catalog["tasks"][0]["status"] = "not_a_status"
            path = Path(tmp) / "tasks.yaml"
            dump_yaml(path, catalog)
            code, out, err = run(["--check", "--output", str(path)])
            self.assertEqual(code, 1, f"stdout={out} stderr={err}")
            self.assertIn("FAIL", out)
            self.assertIn("illegal status", out)

    def test_duplicate_id_and_missing_dependency_are_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            catalog = yaml.safe_load(TASKS_YAML.read_text(encoding="utf-8"))
            catalog["tasks"][1]["task_id"] = catalog["tasks"][0]["task_id"]
            catalog["tasks"][0]["depends_on"] = ["TASK-DOES-NOT-EXIST"]
            path = Path(tmp) / "tasks.yaml"
            dump_yaml(path, catalog)
            code, out, _ = run(["--check", "--output", str(path)])
            self.assertEqual(code, 1)
            self.assertIn("duplicate task_id", out)
            self.assertIn("unknown dependency", out)

    def test_claimed_task_requires_legal_claim(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            catalog = yaml.safe_load(TASKS_YAML.read_text(encoding="utf-8"))
            claimed = next(t for t in catalog["tasks"] if t["status"] == "claimed")
            claimed["claim"] = {"claim_id": "x"}
            path = Path(tmp) / "tasks.yaml"
            dump_yaml(path, catalog)
            code, out, _ = run(["--check", "--output", str(path)])
            self.assertEqual(code, 1)
            self.assertIn("legal claim", out)

    def test_comments_and_key_order_do_not_affect_shadow_check(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            catalog = yaml.safe_load(TASKS_YAML.read_text(encoding="utf-8"))
            path = Path(tmp) / "tasks.yaml"
            dump_yaml(path, catalog, sort_keys=True, comments="# reordered + commented\n")
            code, out, err = run(["--check", "--output", str(path)])
            self.assertEqual(code, 0, f"stdout={out} stderr={err}")
            self.assertIn("132", out)


class EventProjectionTests(unittest.TestCase):
    """EVENT period: replay claim / pcr / takeover / release / complete."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name)
        self.state_dir = self.root / "state"
        self.cards_dir = self.root / "cards"
        self.source = self.root / "source.yaml"
        self.output = self.root / "projected.yaml"
        self.cards_dir.mkdir()
        for task_id, status in (
            ("TASK-A", "completed"), ("TASK-B", "ready"),
            ("TASK-C", "ready_for_refinement"),
        ):
            (self.cards_dir / f"{task_id}.md").write_text(
                f"# {task_id}\n\n| 属性 | 值 |\n|---|---|\n| 状态 | {status} |\n",
                encoding="utf-8",
            )
        write_events(self.state_dir, "TASK-A", [
            event("TASK-A", "claim", 1, 1),
            event("TASK-A", "pcr", 2, 1),
            event("TASK-A", "takeover", 3, 2, owner_machine="dev-machine-b"),
            event("TASK-A", "complete", 4, 2, owner_machine="dev-machine-b",
                  merge_commit_sha="m" * 40, verified_head_sha="v" * 40, gate_ref="gate.json"),
        ])
        write_events(self.state_dir, "TASK-B", [
            event("TASK-B", "claim", 1, 1),
            event("TASK-B", "release", 2, 1),
        ])
        dump_yaml(self.source, fixture_catalog())
        dump_yaml(self.output, fixture_catalog())

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def _args(self) -> list[str]:
        return [
            "--state-dir", str(self.state_dir),
            "--cards-dir", str(self.cards_dir),
            "--output", str(self.output),
        ]

    def test_replay_produces_expected_state_and_is_checkable(self) -> None:
        code, out, err = run(["--events-required", *self._args()])
        self.assertEqual(code, 0, f"stdout={out} stderr={err}")
        text = self.output.read_text(encoding="utf-8")
        self.assertTrue(text.startswith("# GENERATED — do not edit"))
        catalog = yaml.safe_load(text)
        tasks = {t["task_id"]: t for t in catalog["tasks"]}
        a = tasks["TASK-A"]
        self.assertEqual(a["status"], "completed")
        self.assertEqual(a["claim"]["claim_id"], "claim-TASK-A-2")
        self.assertEqual(a["claim"]["claim_epoch"], 2)
        self.assertEqual(a["claim"]["owner_machine"], "dev-machine-b")
        self.assertEqual(a["completion"]["merge_commit_sha"], "m" * 40)
        self.assertEqual(a["completion"]["verified_head_sha"], "v" * 40)
        b = tasks["TASK-B"]
        self.assertEqual(b["status"], "ready")
        self.assertNotIn("claim", b)
        self.assertEqual(tasks["TASK-C"]["status"], "ready_for_refinement")

        code, out, err = run(["--check", "--events-required", *self._args()])
        self.assertEqual(code, 0, f"stdout={out} stderr={err}")
        self.assertIn("PASS", out)

    def test_semantic_equivalence_ignores_key_order_and_comments(self) -> None:
        self.assertEqual(run(["--events-required", *self._args()])[0], 0)
        original = self.output.read_text(encoding="utf-8")
        reordered = self.root / "reordered.yaml"
        dump_yaml(
            reordered, yaml.safe_load(original), sort_keys=True,
            comments="# human comment above generated header\n\n",
        )
        self.assertNotEqual(reordered.read_text(encoding="utf-8"), original)
        code, out, err = run([
            "--check", "--events-required",
            "--state-dir", str(self.state_dir), "--cards-dir", str(self.cards_dir),
            "--output", str(reordered),
        ])
        self.assertEqual(code, 0, f"stdout={out} stderr={err}")

    def test_tampered_status_is_detected(self) -> None:
        self.assertEqual(run(["--events-required", *self._args()])[0], 0)
        catalog = yaml.safe_load(self.output.read_text(encoding="utf-8"))
        next(t for t in catalog["tasks"] if t["task_id"] == "TASK-A")["status"] = "ready"
        dump_yaml(self.output, catalog)
        code, out, _ = run(["--check", "--events-required", *self._args()])
        self.assertEqual(code, 1)
        self.assertIn("FAIL", out)
        self.assertIn("TASK-A.status", out)

    def test_dry_run_writes_nothing(self) -> None:
        before = self.output.read_bytes()
        code, out, err = run(["--events-required", "--dry-run", *self._args()])
        self.assertEqual(code, 0, f"stdout={out} stderr={err}")
        self.assertIn("# GENERATED — do not edit", out)
        self.assertEqual(self.output.read_bytes(), before)

    def test_shadow_projection_write_is_refused(self) -> None:
        before = self.output.read_bytes()
        code, _, err = run(self._args())
        self.assertEqual(code, 2)
        self.assertIn("authoritative", err)
        self.assertEqual(self.output.read_bytes(), before)

    def test_empty_events_required_check_is_a_clean_precondition_failure(self) -> None:
        empty = self.root / "empty-state"
        empty.mkdir()
        code, out, err = run([
            "--check", "--events-required",
            "--state-dir", str(empty), "--cards-dir", str(self.cards_dir),
            "--output", str(self.source),
        ])
        self.assertNotEqual(code, 0)
        self.assertEqual(code, 2)
        self.assertIn("EVENT period is not ready", err)

    def test_missing_catalog_is_an_io_error(self) -> None:
        code, _, err = run([
            "--check", "--output", str(self.root / "does-not-exist.yaml"),
        ])
        self.assertEqual(code, 3)
        self.assertIn("IO ERROR", err)

    def test_broken_event_chain_is_reported(self) -> None:
        (self.state_dir / "TASK-A" / "0002-pcr.json").unlink()
        before = self.output.read_bytes()
        code, out, err = run(["--events-required", *self._args()])
        self.assertEqual(code, 1, f"stdout={out} stderr={err}")
        self.assertIn("gaps or duplicates", err)
        self.assertEqual(self.output.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
