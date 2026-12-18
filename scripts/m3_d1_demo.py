#!/usr/bin/env python3
"""M3-D1 demo: repository registry + real Git worktree isolation.

Through the real `maestro-desktop` GUI on an isolated fresh database (the real
DB is backed up and restored in `finally`):

    1. migrate via Diagnostics;
    2. 工作区与集成: register a real git repository via `repository.add`
       (real `project_repositories` row) -> `repository.list/get` over IPC;
    3. create a real work item (declared `workItem.create` with repository_id),
       iteration and development task through the real daemon IPC;
    4. 工作区与集成: real form `workspace.create` -> backend materializes a
       development-task node task / run and runs real `git worktree add`;
    5. modify the worktree and press `刷新工作区 <id>` -> real
       `workspace.capture` marks it dirty;
    6. press `移除工作区 <id>` -> real `workspace.remove` runs
       `git worktree remove --force` and deletes the branch;
    7. clean restart: repository and workspace record persist.

Outputs under `--evidence-dir` (default evidence/m3-d1/): report.json,
gate.json, screenshots/m3-d1-*.png, optional demo/*.mov recording.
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

WI_TITLE = "M3-D1 worktree isolation"
ITER_NAME = "Iteration 1"
TASK_KEY = "T-1"
TASK_TITLE = "Isolate a real worktree"
REPO_NAME = "M3 D1 fixture repo"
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


class WorktreeDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report: dict[str, object] = {
            "scenario": "M3-D1-WORKTREE-ISOLATION",
            "head": "",
            "steps": [],
            "screenshots": [],
        }
        self.rec_path = self.demo / "M3-D1-worktree-isolation-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None

    def fill_field(self, pid: int, label: str, text: str, attempts: int = 3) -> bool:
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
        (self.logs / f"m3d1-fill-{safe}-dump.txt").write_text(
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
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            return con.execute(sql, params).fetchall()
        finally:
            con.close()

    def db_repositories(self) -> list[tuple[str, str]]:
        return [
            (str(row[0]), str(row[1]))
            for row in self._query(
                "SELECT repository_id, canonical_root FROM project_repositories "
                "ORDER BY created_at"
            )
        ]

    def db_workspaces(self) -> list[tuple[str, str, str, str, str, str]]:
        return [
            tuple(str(cell) for cell in row)
            for row in self._query(
                "SELECT workspace_id, canonical_path, branch_name, dirty_state, "
                "lease_state, node_task_id FROM task_workspaces ORDER BY created_at"
            )
        ]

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
        commands = [
            ["init", "-b", "main"],
            ["config", "user.email", "m3-d1@example.test"],
            ["config", "user.name", "M3 D1 Demo"],
        ]
        for args in commands:
            result = git(repo, *args)
            if result.returncode != 0:
                raise RuntimeError(f"git {args} failed: {result.stderr!r}")
        (repo / "README.md").write_text("M3 D1 worktree fixture\n", encoding="utf-8")
        git(repo, "add", "README.md")
        committed = git(repo, "commit", "-m", "fixture initial commit")
        if committed.returncode != 0:
            raise RuntimeError(f"git commit failed: {committed.stderr!r}")
        head = git(repo, "rev-parse", "HEAD").stdout.decode().strip()
        return repo, head

    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M3-D1 worktree isolation demo | head={head}")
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
            fixture_repo, base_commit = self.prepare_fixture_repo()
            self.report["fixture_repo"] = str(fixture_repo)
            self.report["base_commit"] = base_commit
            proc, out, err = self.launch("m3d1")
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

            # --- register repository through real GUI --------------------
            if not self.press(pid, "工作区与集成", 20):
                raise RuntimeError("could not navigate to 工作区与集成")
            if not self.wait_for_token(pid, "登记仓库", 20):
                raise RuntimeError("workspace page did not render")
            typed = self.fill_field(pid, "仓库目录", str(fixture_repo))
            typed = self.fill_field(pid, "仓库名称", REPO_NAME) and typed
            repo_added = typed and self.press_until(
                pid, "登记仓库", lambda: len(self.db_repositories()) == 1)
            repositories = self.db_repositories()
            repo_id = repositories[0][0] if repositories else ""
            repo_ipc = ipc("repository.list", {"project_id": "project-m0"},
                           "cid-m3d1-repo-list")
            repo_items = repo_ipc.get("result", {}).get("items", [])
            if not self.step("repository_add_gui",
                             repo_added and len(repositories) == 1
                             and repo_id.startswith("repo-")
                             and repo_items and repo_items[0].get("repository_id") == repo_id
                             and repo_items[0].get("git_available") is True,
                             repository_id=repo_id or None,
                             canonical_root=repositories[0][1] if repositories else None):
                raise RuntimeError("repository.add through GUI failed")
            repo_get = ipc("repository.get", {"id": repo_id}, "cid-m3d1-repo-get")
            if not self.step("repository_list_get_ipc",
                             repo_get.get("result", {}).get("repository_id") == repo_id
                             and repo_get["result"].get("default_branch") == "main"):
                raise RuntimeError("repository.list/get over real IPC failed")
            self.report["repository_id"] = repo_id
            self.snap(pid, "m3-d1-repository-registered.png")

            # --- seed work item / iteration / task via real IPC ----------
            wi = ipc("workItem.create", {
                "project_id": "project-m0",
                "title": WI_TITLE,
                "description": "M3 D1 worktree demo",
                "priority": "normal",
                "repository_id": repo_id,
                "idempotency_key": "m3d1-wi-1",
            }, "cid-m3d1-wi")
            work_item_id = str(wi.get("result", {}).get("work_item_id") or "")
            revision_id = str(wi.get("result", {}).get("current_revision_id") or "")
            iter_created = ipc("iteration.create", {
                "work_item_id": work_item_id,
                "work_item_revision_id": revision_id,
                "name": ITER_NAME,
                "goal": "Isolate a real worktree",
                "exit_criteria": ["worktree exists", "capture marks dirty"],
                "idempotency_key": "m3d1-it-1",
            }, "cid-m3d1-it")
            iteration_id = str(iter_created.get("result", {}).get("iteration_id") or "")
            batch = ipc("developmentTask.createBatch", {
                "work_item_id": work_item_id,
                "iteration_id": iteration_id,
                "tasks": [{
                    "task_key": TASK_KEY,
                    "title": TASK_TITLE,
                    "iteration_id": iteration_id,
                    "acceptance_criteria": ["worktree exists"],
                }],
                "idempotency_key": "m3d1-batch-1",
            }, "cid-m3d1-batch")
            task_ids = batch.get("result", {}).get("created_task_ids", [])
            task_id = str(task_ids[0]) if task_ids else ""
            if not self.step("seed_work_item_task_ipc",
                             work_item_id.startswith("wi-")
                             and revision_id.startswith("wr-")
                             and iteration_id.startswith("it-")
                             and task_id.startswith("dt-"),
                             work_item_id=work_item_id or None,
                             iteration_id=iteration_id or None,
                             task_id=task_id or None):
                raise RuntimeError("could not seed work item/iteration/task via IPC")
            self.report["work_item_id"] = work_item_id
            self.report["iteration_id"] = iteration_id
            self.report["development_task_id"] = task_id

            # --- create workspace through real GUI -----------------------
            self.press_until(pid, "登记仓库", lambda: True)  # settle page
            typed = self.fill_field(pid, "仓库 ID", repo_id)
            typed = self.fill_field(pid, "任务 ID", task_id) and typed
            typed = self.fill_field(pid, "基准提交", base_commit) and typed
            created = typed and self.press_until(
                pid, "创建工作区", lambda: len(self.db_workspaces()) == 1)
            rows = self.db_workspaces()
            workspace_id = rows[0][0] if rows else ""
            ws_path = Path(rows[0][1]) if rows else Path("/nonexistent")
            ws_branch = rows[0][2] if rows else ""
            if not self.step("workspace_create_gui",
                             created and len(rows) == 1
                             and workspace_id.startswith("ws-")
                             and ws_path.exists(),
                             workspace_id=workspace_id or None,
                             canonical_path=str(ws_path),
                             lease_state=rows[0][4] if rows else None):
                raise RuntimeError("workspace.create through GUI failed")
            real_head = git(ws_path, "rev-parse", "HEAD").stdout.decode().strip()
            real_branch = git(ws_path, "symbolic-ref", "--short", "HEAD").stdout.decode().strip()
            node_rows = self._query(
                "SELECT COUNT(*) FROM node_tasks WHERE task_kind = 'development_task'")
            run_rows = self._query("SELECT COUNT(*) FROM workflow_runs")
            if not self.step("worktree_git_verified",
                             real_head == base_commit
                             and real_branch == ws_branch
                             and (ws_path / "README.md").exists()
                             and int(node_rows[0][0]) == 1
                             and int(run_rows[0][0]) == 1,
                             real_head=real_head,
                             branch=real_branch,
                             node_tasks=int(node_rows[0][0]),
                             workflow_runs=int(run_rows[0][0])):
                raise RuntimeError("git worktree or persisted node/run rows are wrong")
            ws_ipc = ipc("workspace.list", {}, "cid-m3d1-ws-list")
            ws_get = ipc("workspace.get", {"id": workspace_id}, "cid-m3d1-ws-get")
            ws_items = ws_ipc.get("result", {}).get("items", [])
            if not self.step("workspace_list_get_ipc",
                             len(ws_items) == 1
                             and ws_items[0].get("workspace_id") == workspace_id
                             and ws_get.get("result", {}).get("workspace_id") == workspace_id
                             and ws_get["result"].get("dirty_state") == "clean"):
                raise RuntimeError("workspace.list/get over real IPC failed")
            self.report["workspace_id"] = workspace_id
            self.report["workspace_path"] = str(ws_path)
            self.snap(pid, "m3-d1-workspace-created.png")

            # --- capture: modify worktree and press real refresh button --
            (ws_path / "change.txt").write_text("dirty worktree change\n", encoding="utf-8")

            def dirty_captured() -> bool:
                current = self.db_workspaces()
                return bool(current) and current[0][3] == "dirty"

            captured = self.press_until(
                pid, f"刷新工作区 {workspace_id}", dirty_captured)
            after_capture = self.db_workspaces()
            if not self.step("workspace_capture_gui",
                             captured and after_capture
                             and after_capture[0][3] == "dirty",
                             dirty_state=after_capture[0][3] if after_capture else None):
                raise RuntimeError("workspace.capture through GUI failed")
            self.snap(pid, "m3-d1-workspace-captured.png")

            # --- remove: press real remove button ------------------------
            def removed_in_db() -> bool:
                current = self.db_workspaces()
                return bool(current) and current[0][4] == "orphaned" and not ws_path.exists()

            removed = self.press_until(
                pid, f"移除工作区 {workspace_id}", removed_in_db)
            after_remove = self.db_workspaces()
            branch_left = git(fixture_repo, "branch", "--list", ws_branch).stdout.decode().strip()
            if not self.step("workspace_remove_gui",
                             removed and after_remove
                             and after_remove[0][4] == "orphaned"
                             and after_remove[0][3] == "missing"
                             and not ws_path.exists()
                             and not branch_left,
                             lease_state=after_remove[0][4] if after_remove else None,
                             dirty_state=after_remove[0][3] if after_remove else None,
                             branch_left=branch_left or None):
                raise RuntimeError("workspace.remove through GUI failed")
            self.snap(pid, "m3-d1-workspace-removed.png")

            event_counts = {
                name: self.db_event_count(name)
                for name in (
                    "workspace.created",
                    "workspace.state.changed",
                    "workspace.operation.changed",
                )
            }
            ops = self._query(
                "SELECT operation_type, state FROM workspace_operations "
                "ORDER BY created_at")
            if not self.step("workspace_events_persisted",
                             event_counts["workspace.created"] == 1
                             and event_counts["workspace.state.changed"] == 2
                             and event_counts["workspace.operation.changed"] == 3
                             and len(ops) == 3,
                             events=event_counts,
                             operations=[[str(o[0]), str(o[1])] for o in ops]):
                raise RuntimeError("declared M3 D1 workspace events were not persisted")

            # --- clean restart ------------------------------------------
            exited, code = self.stop_clean(proc, out, err, graceful=True)
            self.step("clean_quit", exited and code == 0, exit_code=code)
            proc = out = err = None
            proc2, out2, err2 = self.launch("m3d1-restart")
            pid2 = proc2.pid
            if not self.wait_for_token(pid2, "AXWindow", 45):
                raise RuntimeError("client did not restart")
            self.sh([self.axctl, "front", str(pid2)])
            self.open_diagnostics(pid2)
            repo_after = ipc("repository.list", {"project_id": "project-m0"},
                             "cid-m3d1-repo-list2")
            ws_after = ipc("workspace.get", {"id": workspace_id}, "cid-m3d1-ws-get2")
            repo_items2 = repo_after.get("result", {}).get("items", [])
            ws_view2 = ws_after.get("result", {})
            persisted = (
                len(repo_items2) == 1
                and repo_items2[0].get("repository_id") == repo_id
                and ws_view2.get("workspace_id") == workspace_id
                and ws_view2.get("lease_state") == "orphaned"
                and ws_view2.get("dirty_state") == "missing"
            )
            if not self.step("state_persists_after_restart", persisted,
                             repositories=len(repo_items2),
                             lease_state=ws_view2.get("lease_state"),
                             dirty_state=ws_view2.get("dirty_state")):
                raise RuntimeError("M3 D1 state did not persist across restart")
            if not self.press(pid2, "工作区与集成", 20):
                raise RuntimeError("could not navigate to 工作区与集成 after restart")
            self.wait_for_token(pid2, "工作区列表（1）", 20)
            self.snap(pid2, "m3-d1-after-restart.png")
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
                "scenario": "M3-D1-WORKTREE-ISOLATION",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "repository_add_gui": verdict("repository_add_gui"),
                "repository_list_get_ipc": verdict("repository_list_get_ipc"),
                "seed_work_item_task_ipc": verdict("seed_work_item_task_ipc"),
                "workspace_create_gui": verdict("workspace_create_gui"),
                "worktree_git_verified": verdict("worktree_git_verified"),
                "workspace_list_get_ipc": verdict("workspace_list_get_ipc"),
                "workspace_capture_gui": verdict("workspace_capture_gui"),
                "workspace_remove_gui": verdict("workspace_remove_gui"),
                "workspace_events_persisted": verdict("workspace_events_persisted"),
                "state_persists_after_restart": verdict("state_persists_after_restart"),
                "repository_id": self.report.get("repository_id"),
                "workspace_id": self.report.get("workspace_id"),
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M3-D1 worktree isolation demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M3-D1 worktree isolation demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY))
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--no-record", action="store_true")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m3-d1"))
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    return WorktreeDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
