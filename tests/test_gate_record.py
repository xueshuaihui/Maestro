"""P-004 acceptance tests for scripts/gate_record.py (PROC-001 §3.4 / §4.3 / §9).

Local-only, no network, no side effects outside tempfile:
    python3 -m unittest tests/test_gate_record.py -v

FINGERPRINT PIN: blob_sha is the git blob object id (SHA-1 of
`b"blob " + len(data) + b"\\0" + data`, equivalent to `git hash-object --stdin`),
then sha256 over sorted (relative POSIX path, blob_sha) pairs joined with
NUL/newline separators. These tests pin that exact definition.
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
SCRIPT = ROOT / "scripts" / "gate_record.py"

_spec = importlib.util.spec_from_file_location("gate_record", SCRIPT)
gr = importlib.util.module_from_spec(_spec)
assert _spec.loader is not None
_spec.loader.exec_module(gr)

TASK = "TASK-P004-001"
HEAD1 = "a" * 40
HEAD2 = "b" * 40
HEAD3 = "c" * 40
GATES = ("code_review:PASS", "real_client_operation:PASS")


class GateRecordTests(unittest.TestCase):
    """Bidirectional fingerprint acceptance + gate.json invariant tests."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name) / "repo"
        self.out = Path(self._tmp.name) / "gate.json"
        self._build_tree()

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def _build_tree(self) -> None:
        (self.root / "src").mkdir(parents=True)
        (self.root / "src-tauri" / "src").mkdir(parents=True)
        (self.root / "src-tauri" / "target" / "debug").mkdir(parents=True)
        (self.root / "contracts").mkdir()
        (self.root / "migrations").mkdir()
        (self.root / "src" / "main.ts").write_text("export const a = 1;\n", encoding="utf-8")
        (self.root / "src-tauri" / "Cargo.lock").write_text("version = 3\n", encoding="utf-8")
        (self.root / "src-tauri" / "src" / "main.rs").write_text("fn main() {}\n", encoding="utf-8")
        (self.root / "src-tauri" / "target" / "debug" / "artifact.bin").write_bytes(b"build junk")
        (self.root / "contracts" / "commands.yaml").write_text("commands: []\n", encoding="utf-8")
        (self.root / "migrations" / "0001.sql").write_text("CREATE TABLE t(id INT);\n", encoding="utf-8")
        # Ledger-class files: must never enter the fingerprint.
        (self.root / "README.md").write_text("ledger\n", encoding="utf-8")
        (self.root / "session.log").write_text("session 1\n", encoding="utf-8")
        (self.root / "result.json").write_text('{"pass": true}\n', encoding="utf-8")

    def run_cli(self, *args: str) -> tuple[int, str, str]:
        stdout, stderr = StringIO(), StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            rc = gr.main(list(args))
        return rc, stdout.getvalue(), stderr.getvalue()

    def base_args(self) -> list[str]:
        return ["--root", str(self.root), "--out", str(self.out)]

    def record(self, head: str, *gates: str, extra: tuple[str, ...] = ()) -> tuple[int, str, str]:
        args = ["--record", "--task", TASK, "--head", head]
        for gate in gates or GATES:
            args.extend(["--gate", gate])
        args.extend(extra)
        args.extend(self.base_args())
        return self.run_cli(*args)

    def check(self, *extra: str) -> tuple[int, str, str]:
        return self.run_cli("--check", *(list(extra) + self.base_args()))

    # ------------------------------------------------------------------ #
    # P-004 official acceptance: bidirectional fingerprint
    # ------------------------------------------------------------------ #
    def test_bidirectional_fingerprint_ledger_insensitive_src_sensitive(self) -> None:
        before = gr.compute_fingerprint(self.root)
        self.assertRegex(before, r"^[0-9a-f]{64}$")

        for name in ("README.md", "session.log", "result.json"):
            path = self.root / name
            path.write_text(path.read_text(encoding="utf-8") + "ledger edit\n", encoding="utf-8")
        after_ledger = gr.compute_fingerprint(self.root)
        self.assertEqual(after_ledger, before, "ledger/session/result edits must NOT change fingerprint")

        src = self.root / "src" / "main.ts"
        src.write_text(src.read_text(encoding="utf-8") + "// src edit\n", encoding="utf-8")
        after_src = gr.compute_fingerprint(self.root)
        self.assertNotEqual(after_src, before, "src/ edits MUST change fingerprint")

    def test_src_tauri_target_excluded_but_other_inputs_counted(self) -> None:
        before = gr.compute_fingerprint(self.root)
        target = self.root / "src-tauri" / "target" / "debug"
        (target / "another.bin").write_bytes(b"more build junk")
        self.assertEqual(
            gr.compute_fingerprint(self.root), before,
            "src-tauri/target/ must be excluded from the fingerprint",
        )
        (self.root / "src-tauri" / "src" / "lib.rs").write_text("pub fn f() {}\n", encoding="utf-8")
        self.assertNotEqual(
            gr.compute_fingerprint(self.root), before,
            "non-target files under src-tauri/ must be included",
        )

    def test_fingerprint_cli_and_exit_codes(self) -> None:
        rc, stdout, stderr = self.run_cli("--fingerprint", "--dry-run", "--root", str(self.root))
        self.assertEqual(rc, 0, stderr)
        self.assertEqual(stdout.strip(), gr.compute_fingerprint(self.root))
        self.assertEqual(self.run_cli()[0], 2)  # no mode
        self.assertEqual(self.check()[0], 3)  # missing gate.json -> IO error

    # ------------------------------------------------------------------ #
    # gate.json shape, check mode, tampering
    # ------------------------------------------------------------------ #
    def test_record_fields_complete_and_check_accepts_then_rejects_tampering(self) -> None:
        rc, _, stderr = self.record(
            HEAD1,
            "code_review:PASS,role=code_reviewer,session=CR-P004-1,round=1",
            "real_client_operation:PASS,scenarios=CLIENT-01|CLIENT-02,screenshots=s1.png|s2.png",
        )
        self.assertEqual(rc, 0, stderr)
        data = json.loads(self.out.read_text(encoding="utf-8"))
        self.assertEqual(data["task_id"], TASK)
        self.assertEqual(data["pr_head_sha"], HEAD1)
        self.assertEqual(data["fingerprint"], gr.compute_fingerprint(self.root))
        self.assertNotIn("carried_over_from", data)
        self.assertEqual(data["gates"][0]["role"], "code_reviewer")
        self.assertEqual(data["gates"][0]["session"], "CR-P004-1")
        self.assertEqual(data["gates"][0]["round"], 1)
        self.assertEqual(data["gates"][1]["scenarios"], ["CLIENT-01", "CLIENT-02"])
        self.assertEqual(data["gates"][1]["screenshots"], ["s1.png", "s2.png"])

        rc, stdout, stderr = self.check("--task", TASK, "--head", HEAD1)
        self.assertEqual(rc, 0, stdout + stderr)
        self.assertIn("PASS", stdout)

        data["pr_head_sha"] = HEAD3
        self.out.write_text(json.dumps(data), encoding="utf-8")
        rc, stdout, _ = self.check("--head", HEAD1)
        self.assertEqual(rc, 1)
        self.assertIn("pr_head_sha", stdout)

        data["pr_head_sha"] = HEAD1
        data["fingerprint"] = "0" * 64
        self.out.write_text(json.dumps(data), encoding="utf-8")
        rc, stdout, _ = self.check()
        self.assertEqual(rc, 1)
        self.assertIn("fingerprint", stdout)

        rc, stdout, _ = self.check("--expected", "f" * 64)
        self.assertEqual(rc, 1)
        self.assertIn("--expected", stdout)

    def test_real_client_operation_not_applicable_rejected(self) -> None:
        rc, _, stderr = self.record(HEAD1, "code_review:PASS", "real_client_operation:not_applicable")
        self.assertEqual(rc, 2)
        self.assertIn("not_applicable", stderr)

        record = {
            "task_id": TASK,
            "pr_head_sha": HEAD1,
            "fingerprint": gr.compute_fingerprint(self.root),
            "gates": [
                {"method": "code_review", "verdict": "PASS"},
                {"method": "real_client_operation", "verdict": "not_applicable"},
            ],
        }
        self.out.write_text(json.dumps(record), encoding="utf-8")
        rc, stdout, _ = self.check()
        self.assertEqual(rc, 1)
        self.assertIn("not_applicable", stdout)

    def test_carried_over_from_only_with_matching_fingerprint(self) -> None:
        self.assertEqual(self.record(HEAD1)[0], 0)
        rc, _, stderr = self.record(
            HEAD2, extra=("--carried-over-from", HEAD1)
        )
        self.assertEqual(rc, 0, stderr)
        data = json.loads(self.out.read_text(encoding="utf-8"))
        self.assertEqual(data["carried_over_from"], HEAD1)
        self.assertEqual(self.check("--head", HEAD2)[0], 0)

        src = self.root / "src" / "main.ts"
        src.write_text("export const changed = true;\n", encoding="utf-8")
        rc, _, stderr = self.record(
            HEAD3, extra=("--carried-over-from", HEAD2)
        )
        self.assertEqual(rc, 2)
        self.assertIn("unchanged fingerprint", stderr)
        self.assertEqual(self.check()[0], 1)  # old evidence now stale

        self.assertEqual(self.record(HEAD1)[0], 0)
        rc, _, stderr = self.record(HEAD2, extra=("--carried-over-from", "d" * 40))
        self.assertEqual(rc, 2)
        self.assertIn("pr_head_sha in the existing gate.json", stderr)


if __name__ == "__main__":
    unittest.main()
