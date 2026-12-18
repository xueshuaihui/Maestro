#!/usr/bin/env python3
"""M3-D3 demo: QA/rework minimal closed loop + M3 acceptance demo.

Through the real `maestro-desktop` GUI on an isolated fresh database (the real
DB is backed up and restored in `finally`):

    1. migrate via Diagnostics;
    2. seed a real scope through declared IPC: repository.add -> workItem.create
       -> iteration.create -> developmentTask.createBatch -> workspace.create
       (real run + development_task node task), then add the QA workflow_node
       fixture row (contract 1.7.0 declares no QA-node creation command);
    3. 缺陷与返工: register a defect through the real form
       (`defect.create` verifies QA node scope and persists open);
    4. verify `defect.list/get` over IPC (including negative filter);
    5. triage the defect through the real form (`defect.triage` -> triaged),
       create a rework cycle through the real form (`rework.createCycle` ->
       opened, defect in_rework), verify `rework.list/get` over IPC;
    6. press `推进返工 <id> <state>` through opened -> assigned -> fixing ->
       fix_review -> qa_pending -> retesting; a real close attempt without fix
       and QA retest evidence is rejected by the GUI surface; a stale
       `expected_version` is rejected over real IPC; then reopened -> escalated
       -> accepted_risk with a resolution note;
    7. verify `rework.list/get` terminal projection, declared events persisted
       and clean restart persistence of defect/cycle rows.

Outputs under `--evidence-dir` (default evidence/m3-d3/): report.json,
gate.json, screenshots/m3-d3-*.png, optional demo/*.mov recording.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def _load(path: Path, name: str):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


m0_smoke = _load(ROOT / "scripts/m0_smoke.py", "maestro_m0_smoke")
m0_acc = _load(ROOT / "scripts/m0_acceptance.py", "maestro_m0_acceptance")

WI_TITLE = "M3-D3 defect rework"
ITER_NAME = "Iteration 1"
TASK_KEY = "T-1"
TASK_TITLE = "Fix reported defect"
REPO_NAME = "M3 D3 fixture repo"
QA_NODE_KEY = "qa-fixture"
QA_NODE_ID = "nd-m0-qa-fixture"
QA_NODE_TASK_ID = "nt-qa-m3-d3-demo"
DEFECT_TITLE = "Retry button loses input"
DEFECT_DESCRIPTION = "The form clears values after a failed retry"
TEST_COMMIT = "abc1234"
RESOLUTION_NOTE = "Accepted risk: retry limitation documented"
RUNTIME_FILE = (Path.home() / "Library/Application Support/local.maestro.desktop"
                / "runtime/daemon.json")


def ipc(method: str, params: dict[str, object], cid: str) -> dict[str, object]:
    record = json.loads(RUNTIME_FILE.read_text(encoding="utf-8"))
    port = int(record["port"])
    token = record["token"]
    envelope = {
        "auth": token,
        "request": {"jsonrpc": "2.0", "id": cid, "method": method, "params": params},
    }
    with socket.create_connection(("127.0.0.1", port), timeout=5) as sock:
        sock.sendall((json.dumps(envelope) + "\n").encode())
        data = b""
        while not data.endswith(b"\n"):
            chunk = sock.recv(65536)
            if not chunk:
                break
            data += chunk
    shell = json.loads(data.decode())
    return shell.get("response", shell)


def git(repo: Path, *args: str) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False,
    )


class DefectReworkDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report: dict[str, object] = {
            "scenario": "M3-D3-DEFECT-REWORK",
            "head": "",
            "steps": [],
            "screenshots": [],
        }
        self.rec_path = self.demo / "M3-D3-defect-rework-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None

    def fill_field(self, pid: int, label: str, text: str, attempts: int = 4) -> bool:
        expected = f"T=[{label}] D=[{label}] V=[{text}]"
        for attempt in range(attempts):
            self.activate(pid)
            focused = self.press(pid, label, 15)
            time.sleep(0.25)
            focused = self.press(pid, label, 15) and focused
            time.sleep(0.3)
            kt = self.sh([self.keyctl, "type", text])
            deadline = time.time() + 3.0
            while time.time() < deadline:
                if expected in self.dump(pid):
                    return True
                time.sleep(0.3)
            print(f"  [debug] fill_field label={label!r} attempt={attempt} "
                  f"focus={focused} keyctl={kt.returncode}", flush=True)
        safe = label.replace(" ", "_")
        (self.logs / f"m3d3-fill-{safe}-dump.txt").write_text(
            self.dump(pid), encoding="utf-8")
        return False

    def start_recording(self) -> None:
        self.demo.mkdir(parents=True, exist_ok=True)
        if self.args.no_record:
            self.step("demo_recording_skipped", True, reason="--no-record")
            return
        self.rec_path.unlink(missing_ok=True)
        self.rec_proc = subprocess.Popen(
            ["screencapture", "-x", "-v", str(self.rec_path)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        self.report["recording"] = str(self.rec_path.relative_to(ROOT))
        self.step("demo_recording_started", True)

    def stop_recording(self) -> None:
        if self.rec_proc is None:
            return
        proc = self.rec_proc
        if proc.poll() is None:
            proc.send_signal(signal.SIGINT)
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
        self.rec_proc = None
        time.sleep(0.5)
        size = self.rec_path.stat().st_size if self.rec_path.exists() else 0
        self.step("demo_recording_saved", size > 0, bytes=size)

    def snap(self, pid: int, name: str) -> None:
        self.screenshot(pid, name)
        self.report["screenshots"].append(f"screenshots/{name}")

    def press_until(self, pid: int, label: str, predicate,
                    attempts: int = 4, per_attempt: float = 8.0) -> bool:
        for _ in range(attempts):
            if predicate():
                return True
            if self.press(pid, label, 15):
                deadline = time.time() + per_attempt
                while time.time() < deadline:
                    if predicate():
                        return True
                    time.sleep(0.4)
        return bool(predicate())

    def _query(self, sql: str, params: tuple[object, ...] = ()) -> list[tuple]:
        if not m0_smoke.DB.exists():
            return []
        con = sqlite3.connect(str(m0_smoke.DB), timeout=10)
        try:
            return con.execute(sql, params).fetchall()
        finally:
            con.close()

    def db_defect(self, defect_id: str) -> tuple[str, str | None, str | None] | None:
        rows = self._query(
            "SELECT status, target_development_task_id, closed_at FROM defects "
            "WHERE defect_id = ?",
            (defect_id,),
        )
        if not rows:
            return None
        return (str(rows[0][0]), rows[0][1], rows[0][2])

    def db_cycle(self, cycle_id: str) -> tuple[str, int, str] | None:
        rows = self._query(
            "SELECT state, round_no, defect_id FROM rework_cycles "
            "WHERE rework_cycle_id = ?",
            (cycle_id,),
        )
        if not rows:
            return None
        return (str(rows[0][0]), int(rows[0][1]), str(rows[0][2]))

    def db_event_count(self, event_type: str) -> int:
        rows = self._query(
            "SELECT COUNT(*) FROM events WHERE event_type = ?", (event_type,)
        )
        return int(rows[0][0]) if rows else 0

    def prepare_fixture_repo(self) -> tuple[Path, str]:
        repo = self.evidence / "fixture-repo"
        if repo.exists():
            shutil.rmtree(repo)
        repo.mkdir(parents=True, exist_ok=True)
        for args in (
            ["init", "-b", "main"],
            ["config", "user.email", "m3-d3@example.test"],
            ["config", "user.name", "M3 D3 Demo"],
        ):
            result = git(repo, *args)
            if result.returncode != 0:
                raise RuntimeError(f"git {args} failed: {result.stderr!r}")
        (repo / "README.md").write_text("M3 D3 rework fixture\n", encoding="utf-8")
        git(repo, "add", "README.md")
        committed = git(repo, "commit", "-m", "fixture initial commit")
        if committed.returncode != 0:
            raise RuntimeError(f"git commit failed: {committed.stderr!r}")
        head = git(repo, "rev-parse", "HEAD").stdout.decode().strip()
        return repo, head

    def seed_qa_node(self, workflow_run_id: str, now_iso: str) -> bool:
        con = sqlite3.connect(str(m0_smoke.DB), timeout=10)
        try:
            con.execute(
                "INSERT OR IGNORE INTO workflow_nodes (node_definition_id, "
                "workflow_version_id, node_key, title, node_type, instruction_template) "
                "VALUES (?, 'wv-m0-skeleton', ?, 'QA verification', 'agent_task', '')",
                (QA_NODE_ID, QA_NODE_KEY),
            )
            con.execute(
                "INSERT INTO node_tasks (node_task_id, workflow_run_id, task_kind, "
                "node_definition_id, node_key, generation_no, title, node_type, state, "
                "created_at, updated_at) VALUES (?, ?, 'workflow_node', ?, ?, 0, "
                "'QA verification', 'agent_task', 'ready', ?, ?)",
                (QA_NODE_TASK_ID, workflow_run_id, QA_NODE_ID, QA_NODE_KEY,
                 now_iso, now_iso),
            )
            con.commit()
        except sqlite3.Error as error:
            print(f"  [debug] seed qa fixture failed: {error}", flush=True)
            return False
        finally:
            con.close()
        rows = self._query(
            "SELECT task_kind, workflow_run_id, node_key FROM node_tasks "
            "WHERE node_task_id = ?",
            (QA_NODE_TASK_ID,),
        )
        return (len(rows) == 1 and rows[0][0] == "workflow_node"
                and str(rows[0][1]) == workflow_run_id and rows[0][2] == QA_NODE_KEY)

    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M3-D3 defect rework demo | head={head}")
        if not self.ensure_binary(head):
            print("ERROR: no usable release binary", file=sys.stderr)
            return 3
        self.report["binary"] = str(self.binary)
        if not self.compile_tools():
            return 3
        self.step("prepare_environment", True, head=head, binary=str(self.binary))
        self.start_recording()

        self.backup_db()
        self.clear_db()
        proc = None
        out = err = None
        ok = False
        try:
            proc, out, err = self.launch("m3d3")
            pid = proc.pid
            if not self.wait_for_token(pid, "AXWindow", 45):
                raise RuntimeError("real client window did not appear")
            self.sh([self.axctl, "front", str(pid)])
            if not self.open_diagnostics(pid):
                raise RuntimeError("could not open Diagnostics / daemon RUNNING")
            if not self.press(pid, "Create / Migrate", 20):
                raise RuntimeError("could not press Create / Migrate")
            migrated = self.wait_db(
                lambda s: str(s.get("schema_version") or "").startswith("1.4."), 45)
            if not self.step("db_migrate_gui",
                             str(migrated.get("schema_version") or "").startswith("1.4."),
                             schema_version=migrated.get("schema_version")):
                raise RuntimeError("fresh database did not migrate")

            # --- real scope: repo/work item/iteration/task/workspace ----
            fixture_repo, base_commit = self.prepare_fixture_repo()
            self.report["fixture_repo"] = str(fixture_repo)
            self.report["base_commit"] = base_commit
            repo_added = ipc("repository.add", {
                "project_id": "project-m0",
                "canonical_root": str(fixture_repo.resolve()),
                "name": REPO_NAME,
                "idempotency_key": "m3d3-repo-1",
            }, "cid-m3d3-repo")
            repo_id = str(repo_added.get("result", {}).get("repository_id") or "")
            wi = ipc("workItem.create", {
                "project_id": "project-m0",
                "title": WI_TITLE,
                "description": "M3 D3 defect rework demo",
                "priority": "normal",
                "repository_id": repo_id,
                "idempotency_key": "m3d3-wi-1",
            }, "cid-m3d3-wi")
            work_item_id = str(wi.get("result", {}).get("work_item_id") or "")
            revision_id = str(wi.get("result", {}).get("current_revision_id") or "")
            iter_created = ipc("iteration.create", {
                "work_item_id": work_item_id,
                "work_item_revision_id": revision_id,
                "name": ITER_NAME,
                "goal": "defect rework",
                "exit_criteria": ["defect resolved"],
                "idempotency_key": "m3d3-it-1",
            }, "cid-m3d3-it")
            iteration_id = str(iter_created.get("result", {}).get("iteration_id") or "")
            batch = ipc("developmentTask.createBatch", {
                "work_item_id": work_item_id,
                "iteration_id": iteration_id,
                "tasks": [
                    {
                        "task_key": TASK_KEY,
                        "title": TASK_TITLE,
                        "iteration_id": iteration_id,
                        "acceptance_criteria": ["defect retest passes"],
                    },
                ],
                "idempotency_key": "m3d3-batch-1",
            }, "cid-m3d3-batch")
            task_ids = [str(value)
                        for value in batch.get("result", {}).get("created_task_ids", [])]
            development_task_id = task_ids[0] if task_ids else ""
            ws = ipc("workspace.create", {
                "node_task_id": development_task_id,
                "repository_id": repo_id,
                "base_commit": base_commit,
                "workspace_type": "git_worktree",
                "idempotency_key": "m3d3-ws-1",
            }, "cid-m3d3-ws")
            workspace_id = str(ws.get("result", {}).get("workspace_id") or "")
            node_task_id = f"nt-{development_task_id}"
            run_rows = self._query(
                "SELECT workflow_run_id FROM node_tasks WHERE node_task_id = ?",
                (node_task_id,),
            )
            workflow_run_id = str(run_rows[0][0]) if run_rows else ""
            if not self.step("fixture_scope_created",
                             bool(repo_id) and bool(work_item_id) and bool(iteration_id)
                             and bool(development_task_id) and bool(workspace_id)
                             and bool(workflow_run_id),
                             repository_id=repo_id,
                             work_item_id=work_item_id,
                             development_task_id=development_task_id,
                             workspace_id=workspace_id,
                             workflow_run_id=workflow_run_id):
                raise RuntimeError("could not create real defect scope")

            now_iso = time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime())
            if not self.step("seed_qa_node_fixture",
                             self.seed_qa_node(workflow_run_id, now_iso),
                             qa_node_task_id=QA_NODE_TASK_ID,
                             workflow_run_id=workflow_run_id):
                raise RuntimeError("could not seed QA workflow node fixture")

            # --- navigate to the real defect/rework page ----------------
            if not self.press(pid, "缺陷与返工", 20):
                raise RuntimeError("could not navigate to 缺陷与返工")
            if not self.wait_for_token(pid, "登记缺陷", 20):
                raise RuntimeError("defect page did not render")
            self.wait_for_token(pid, "缺陷列表（0）", 15)
            self.step("defect_page_open", "登记缺陷" in self.dump(pid))

            # --- register a defect through the real GUI form ------------
            typed = self.fill_field(pid, "QA 节点任务 ID", QA_NODE_TASK_ID)
            typed = self.fill_field(pid, "缺陷标题", DEFECT_TITLE) and typed
            typed = self.fill_field(pid, "缺陷描述", DEFECT_DESCRIPTION) and typed
            typed = self.fill_field(pid, "测试提交哈希", TEST_COMMIT) and typed
            registered = typed and self.press_until(
                pid, "登记缺陷",
                lambda: len(self._query(
                    "SELECT 1 FROM defects WHERE status = 'open'")) == 1)
            rows = self._query(
                "SELECT defect_id, status, severity, title, description, "
                "test_commit_hash, target_development_task_id FROM defects "
                "ORDER BY created_at")
            defect_id = str(rows[0][0]) if rows else ""
            if not self.step("defect_create_gui",
                             registered and len(rows) == 1
                             and defect_id.startswith("df-")
                             and rows[0][1] == "open"
                             and rows[0][2] == "major"
                             and rows[0][3] == DEFECT_TITLE
                             and rows[0][4] == DEFECT_DESCRIPTION
                             and rows[0][5] == TEST_COMMIT
                             and rows[0][6] is None,
                             defect_id=defect_id or None,
                             status=rows[0][1] if rows else None,
                             severity=rows[0][2] if rows else None):
                raise RuntimeError("defect.create through GUI failed")
            self.report["defect_id"] = defect_id
            self.report["work_item_id"] = work_item_id
            self.report["qa_node_task_id"] = QA_NODE_TASK_ID
            self.snap(pid, "m3-d3-defect-created.png")

            # --- IPC defect.list / defect.get ---------------------------
            def_list = ipc("defect.list", {}, "cid-m3d3-def-list")
            def_filtered = ipc("defect.list", {
                "work_item_id": work_item_id,
                "status": "open",
                "severity": "major",
            }, "cid-m3d3-def-filtered")
            def_get = ipc("defect.get", {"id": defect_id}, "cid-m3d3-def-get")
            def_bad = ipc("defect.list", {"status": "bogus"}, "cid-m3d3-def-bad")
            items = def_list.get("result", {}).get("items", [])
            filtered = def_filtered.get("result", {}).get("items", [])
            view = def_get.get("result", {})
            bad_error = def_bad.get("error", {})
            if not self.step("defect_list_get_ipc",
                             len(items) == 1
                             and items[0].get("defect_id") == defect_id
                             and len(filtered) == 1
                             and view.get("defect_id") == defect_id
                             and view.get("work_item_id") == work_item_id
                             and view.get("qa_node_task_id") == QA_NODE_TASK_ID
                             and view.get("status") == "open"
                             and view.get("severity") == "major"
                             and view.get("title") == DEFECT_TITLE
                             and view.get("test_commit_hash") == TEST_COMMIT
                             and "result" not in def_bad
                             and bad_error.get("code") == "IPC_INVALID_ARGUMENT",
                             defect_id=defect_id,
                             filtered=len(filtered),
                             negative_code=bad_error.get("code")):
                raise RuntimeError("defect.list/get over real IPC failed")

            # --- triage through the real GUI form -----------------------
            self.fill_field(pid, "分诊缺陷 ID", defect_id)
            self.fill_field(pid, "分诊目标开发任务 ID", development_task_id)
            triaged = self.press_until(
                pid, "分诊缺陷",
                lambda: (self.db_defect(defect_id) or ("", None, None))[0] == "triaged"
                and (self.db_defect(defect_id) or ("", None, None))[1]
                == development_task_id)
            triage_row = self.db_defect(defect_id)
            if not self.step("defect_triage_gui",
                             triaged and triage_row is not None
                             and triage_row[0] == "triaged"
                             and triage_row[1] == development_task_id,
                             status=triage_row[0] if triage_row else None,
                             target=triage_row[1] if triage_row else None):
                raise RuntimeError("defect.triage through GUI failed")
            self.snap(pid, "m3-d3-defect-triaged.png")

            # --- create rework cycle through the real GUI form ----------
            self.fill_field(pid, "返工缺陷 ID", defect_id)
            self.fill_field(pid, "返工开发任务 ID", development_task_id)
            created_cycle = self.press_until(
                pid, "创建返工",
                lambda: len(self._query(
                    "SELECT 1 FROM rework_cycles")) == 1)
            cycle_rows = self._query(
                "SELECT rework_cycle_id, state, round_no, defect_id, "
                "development_task_id, execution_node_task_id, "
                "qa_retest_node_task_id FROM rework_cycles")
            cycle_id = str(cycle_rows[0][0]) if cycle_rows else ""
            defect_after_cycle = self.db_defect(defect_id)
            if not self.step("rework_create_gui",
                             created_cycle and len(cycle_rows) == 1
                             and cycle_id.startswith("rw-")
                             and cycle_rows[0][1] == "opened"
                             and int(cycle_rows[0][2]) == 1
                             and cycle_rows[0][3] == defect_id
                             and cycle_rows[0][4] == development_task_id
                             and cycle_rows[0][5] == node_task_id
                             and cycle_rows[0][6] == QA_NODE_TASK_ID
                             and defect_after_cycle is not None
                             and defect_after_cycle[0] == "in_rework",
                             rework_cycle_id=cycle_id or None,
                             state=cycle_rows[0][1] if cycle_rows else None,
                             defect_status=defect_after_cycle[0]
                             if defect_after_cycle else None):
                raise RuntimeError("rework.createCycle through GUI failed")
            self.report["rework_cycle_id"] = cycle_id
            self.snap(pid, "m3-d3-rework-created.png")

            # --- IPC rework.list / rework.get ---------------------------
            rw_list = ipc("rework.list", {"page_size": 50}, "cid-m3d3-rw-list")
            rw_filtered = ipc("rework.list", {
                "work_item_id": work_item_id,
                "workflow_run_id": workflow_run_id,
                "node_task_id": QA_NODE_TASK_ID,
                "state": "opened",
            }, "cid-m3d3-rw-filtered")
            rw_get = ipc("rework.get", {"id": cycle_id}, "cid-m3d3-rw-get")
            rw_items = rw_list.get("result", {}).get("items", [])
            rw_fitems = rw_filtered.get("result", {}).get("items", [])
            rw_view = rw_get.get("result", {})
            if not self.step("rework_list_get_ipc",
                             len(rw_items) == 1
                             and rw_items[0].get("rework_cycle_id") == cycle_id
                             and rw_list.get("result", {}).get("next_cursor") is None
                             and len(rw_fitems) == 1
                             and rw_view.get("rework_cycle_id") == cycle_id
                             and rw_view.get("defect_id") == defect_id
                             and rw_view.get("workflow_run_id") == workflow_run_id
                             and rw_view.get("development_task_id") == development_task_id
                             and rw_view.get("execution_node_task_id") == node_task_id
                             and rw_view.get("qa_retest_node_task_id") == QA_NODE_TASK_ID
                             and rw_view.get("state") == "opened"
                             and rw_view.get("round_no") == 1
                             and rw_view.get("version") == 1,
                             version=rw_view.get("version"),
                             state=rw_view.get("state")):
                raise RuntimeError("rework.list/get over real IPC failed")

            # --- advance opened -> retesting via GUI buttons ------------
            for target in ("assigned", "fixing", "fix_review", "qa_pending", "retesting"):
                moved = self.press_until(
                    pid, f"推进返工 {cycle_id} {target}",
                    lambda target=target: (self.db_cycle(cycle_id) or ("", 0, ""))[0]
                    == target)
                row = self.db_cycle(cycle_id)
                if not moved or row is None or row[0] != target:
                    raise RuntimeError(f"rework.transition to {target} through GUI failed")
            rework_progress = self.step(
                "rework_progress_to_retesting",
                (self.db_cycle(cycle_id) or ("", 0, ""))[0] == "retesting"
                and (self.db_defect(defect_id) or ("", None, None))[0] == "retesting",
                cycle_state=(self.db_cycle(cycle_id) or ("", 0, ""))[0],
                defect_status=(self.db_defect(defect_id) or ("", None, None))[0])
            if not rework_progress:
                raise RuntimeError("rework did not reach retesting through GUI")
            self.snap(pid, "m3-d3-rework-retesting.png")

            # --- close without fix/retest evidence is rejected ----------
            close_error = "rework cycle can close only after QA retest on the fix commit"
            bounced = self.press_until(
                pid, f"推进返工 {cycle_id} closed",
                lambda: close_error in self.dump(pid)
                and (self.db_cycle(cycle_id) or ("", 0, ""))[0] == "retesting")
            if not self.step("rework_close_requires_evidence",
                             bounced
                             and (self.db_cycle(cycle_id) or ("", 0, ""))[0] == "retesting",
                             state=(self.db_cycle(cycle_id) or ("", 0, ""))[0]):
                raise RuntimeError("GUI allowed closing rework without evidence")

            # --- stale expected_version is rejected over real IPC -------
            rw_get_now = ipc("rework.get", {"id": cycle_id}, "cid-m3d3-rw-get-v")
            stale_version = int(rw_get_now.get("result", {}).get("version") or 1)
            stale = ipc("rework.transition", {
                "rework_cycle_id": cycle_id,
                "target_state": "reopened",
                "expected_version": stale_version + 50,
                "idempotency_key": "m3d3-stale-1",
            }, "cid-m3d3-rw-stale")
            stale_error = stale.get("error", {})
            if not self.step("rework_transition_version_guard_ipc",
                             "result" not in stale
                             and "expected_version" in str(stale_error.get("message", ""))
                             and (self.db_cycle(cycle_id) or ("", 0, ""))[0] == "retesting",
                             code=stale_error.get("code"),
                             message=stale_error.get("message"),
                             version=stale_version):
                raise RuntimeError("stale expected_version was not rejected")

            # --- reopened -> escalated -> accepted_risk -----------------
            for target in ("reopened", "escalated"):
                moved = self.press_until(
                    pid, f"推进返工 {cycle_id} {target}",
                    lambda target=target: (self.db_cycle(cycle_id) or ("", 0, ""))[0]
                    == target)
                row = self.db_cycle(cycle_id)
                if not moved or row is None or row[0] != target:
                    raise RuntimeError(f"rework.transition to {target} through GUI failed")
            if not self.step("rework_reopen_and_escalate_gui",
                             (self.db_cycle(cycle_id) or ("", 0, ""))[0] == "escalated"
                             and (self.db_defect(defect_id) or ("", None, None))[0]
                             == "escalated",
                             defect_status=(self.db_defect(defect_id)
                                            or ("", None, None))[0]):
                raise RuntimeError("rework reopen/escalate through GUI failed")

            self.fill_field(pid, "返工说明", RESOLUTION_NOTE)
            accepted = self.press_until(
                pid, f"推进返工 {cycle_id} accepted_risk",
                lambda: (self.db_cycle(cycle_id) or ("", 0, ""))[0] == "accepted_risk"
                and (self.db_defect(defect_id) or ("", None, None))[0] == "accepted_risk"
                and (self.db_defect(defect_id) or ("", None, None))[2] is not None)
            final_cycle = self.db_cycle(cycle_id)
            final_defect = self.db_defect(defect_id)
            if not self.step("rework_accepted_risk_gui",
                             accepted and final_cycle is not None
                             and final_cycle[0] == "accepted_risk"
                             and final_defect is not None
                             and final_defect[0] == "accepted_risk"
                             and final_defect[2] is not None,
                             state=final_cycle[0] if final_cycle else None,
                             defect_status=final_defect[0] if final_defect else None):
                raise RuntimeError("rework accepted_risk through GUI failed")
            self.snap(pid, "m3-d3-rework-accepted-risk.png")

            # --- terminal projection over IPC ---------------------------
            rw_final = ipc("rework.get", {"id": cycle_id}, "cid-m3d3-rw-final")
            rw_final_list = ipc("rework.list", {"state": "accepted_risk"},
                                "cid-m3d3-rw-final-list")
            def_final = ipc("defect.get", {"id": defect_id}, "cid-m3d3-def-final")
            rw_final_view = rw_final.get("result", {})
            def_final_view = def_final.get("result", {})
            if not self.step("rework_terminal_projection_ipc",
                             rw_final_view.get("state") == "accepted_risk"
                             and rw_final_view.get("version") == 9
                             and rw_final_view.get("resolution_note") == RESOLUTION_NOTE
                             and rw_final_view.get("closed_at") is not None
                             and len(rw_final_list.get("result", {}).get("items", [])) == 1
                             and def_final_view.get("status") == "accepted_risk"
                             and def_final_view.get("closed_at") is not None,
                             version=rw_final_view.get("version"),
                             resolution_note=rw_final_view.get("resolution_note")):
                raise RuntimeError("terminal rework/defect projection over IPC failed")
            terminal = ipc("rework.transition", {
                "rework_cycle_id": cycle_id,
                "target_state": "assigned",
                "expected_version": 9,
                "idempotency_key": "m3d3-terminal-1",
            }, "cid-m3d3-rw-terminal")
            if not self.step("rework_terminal_state_guard_ipc",
                             "result" not in terminal
                             and (self.db_cycle(cycle_id) or ("", 0, ""))[0]
                             == "accepted_risk"
                             and terminal.get("error", {}).get("code")
                             == "IPC_INVALID_ARGUMENT",
                             code=terminal.get("error", {}).get("code")):
                raise RuntimeError("terminal rework cycle accepted a transition")

            # --- declared events + real rows ----------------------------
            event_counts = {
                name: self.db_event_count(name)
                for name in (
                    "defect.created",
                    "defect.state.changed",
                    "rework.cycle.created",
                    "rework.cycle.state.changed",
                )
            }
            row_counts = self._query(
                "SELECT (SELECT COUNT(*) FROM defects), "
                "(SELECT COUNT(*) FROM rework_cycles)")
            if not self.step("events_persisted",
                             event_counts == {
                                 "defect.created": 1,
                                 "defect.state.changed": 6,
                                 "rework.cycle.created": 1,
                                 "rework.cycle.state.changed": 8,
                             }
                             and bool(row_counts)
                             and tuple(row_counts[0]) == (1, 1),
                             events=event_counts,
                             rows=list(row_counts[0]) if row_counts else []):
                raise RuntimeError("declared M3 D3 events were not persisted")

            # --- clean restart ------------------------------------------
            exited, code = self.stop_clean(proc, out, err, graceful=True)
            self.step("clean_quit", exited and code == 0, exit_code=code)
            proc = out = err = None
            proc2, out2, err2 = self.launch("m3d3-restart")
            pid2 = proc2.pid
            if not self.wait_for_token(pid2, "AXWindow", 45):
                raise RuntimeError("client did not restart")
            self.sh([self.axctl, "front", str(pid2)])
            self.open_diagnostics(pid2)
            def_after = ipc("defect.get", {"id": defect_id}, "cid-m3d3-def-get2")
            rw_after = ipc("rework.get", {"id": cycle_id}, "cid-m3d3-rw-get2")
            persisted = (
                def_after.get("result", {}).get("status") == "accepted_risk"
                and def_after.get("result", {}).get("closed_at") is not None
                and rw_after.get("result", {}).get("state") == "accepted_risk"
                and rw_after.get("result", {}).get("version") == 9
                and rw_after.get("result", {}).get("resolution_note") == RESOLUTION_NOTE
            )
            if not self.press(pid2, "缺陷与返工", 20):
                raise RuntimeError("could not navigate to 缺陷与返工 after restart")
            self.wait_for_token(pid2, "缺陷列表（1）", 20)
            self.wait_for_token(pid2, "返工轮次列表（1）", 20)
            if not self.step("state_persists_after_restart",
                             persisted and "accepted_risk" in self.dump(pid2),
                             defect_status=def_after.get("result", {}).get("status"),
                             rework_state=rw_after.get("result", {}).get("state"),
                             version=rw_after.get("result", {}).get("version")):
                raise RuntimeError("M3 D3 state did not persist across restart")
            self.snap(pid2, "m3-d3-after-restart.png")
            proc, out, err = proc2, out2, err2
            proc2 = None
            ok = True
        except Exception as error:
            print(f"ERROR: {error}", file=sys.stderr)
            self.step("flow_completed", False, error=str(error))
            ok = False
        finally:
            self.stop(proc, out, err)
            self.stop_recording()
            self.restore_db()

        self.report["verdict"] = "PASS" if ok else "FAIL"
        self.report["steps"] = self.steps

        def verdict(action: str) -> str:
            return "PASS" if any(
                s["action"] == action and s["verdict"] == "PASS" for s in self.steps
            ) else "FAIL"

        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        (self.evidence / "gate.json").write_text(
            json.dumps({
                "scenario": "M3-D3-DEFECT-REWORK",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "fixture_scope_created": verdict("fixture_scope_created"),
                "seed_qa_node_fixture": verdict("seed_qa_node_fixture"),
                "defect_create_gui": verdict("defect_create_gui"),
                "defect_list_get_ipc": verdict("defect_list_get_ipc"),
                "defect_triage_gui": verdict("defect_triage_gui"),
                "rework_create_gui": verdict("rework_create_gui"),
                "rework_list_get_ipc": verdict("rework_list_get_ipc"),
                "rework_progress_to_retesting": verdict("rework_progress_to_retesting"),
                "rework_close_requires_evidence": verdict("rework_close_requires_evidence"),
                "rework_transition_version_guard_ipc":
                    verdict("rework_transition_version_guard_ipc"),
                "rework_reopen_and_escalate_gui":
                    verdict("rework_reopen_and_escalate_gui"),
                "rework_accepted_risk_gui": verdict("rework_accepted_risk_gui"),
                "rework_terminal_projection_ipc":
                    verdict("rework_terminal_projection_ipc"),
                "rework_terminal_state_guard_ipc":
                    verdict("rework_terminal_state_guard_ipc"),
                "events_persisted": verdict("events_persisted"),
                "state_persists_after_restart": verdict("state_persists_after_restart"),
                "defect_id": self.report.get("defect_id"),
                "rework_cycle_id": self.report.get("rework_cycle_id"),
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M3-D3 defect rework demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M3-D3 defect rework demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY))
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--no-record", action="store_true")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m3-d3"))
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    return DefectReworkDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
