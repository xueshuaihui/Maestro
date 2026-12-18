#!/usr/bin/env python3
"""M3-D2 demo: artifact registry + handoff accept/consume.

Through the real `maestro-desktop` GUI on an isolated fresh database (the real
DB is backed up and restored in `finally`):

    1. migrate via Diagnostics;
    2. 产物与事件: register a real local artifact file via the real form
       (`artifact.register` verifies the SHA-256 and records size/version);
    3. verify `artifact.list/get` over IPC, press `打开产物 <id>` -> real
       `artifact.open` state=opened, then tamper the file and observe
       hash_mismatch through IPC;
    4. seed a real handoff fixture between two real node tasks of one workflow
       run (produced via real repository/workItem/iteration/task/workspace IPC)
       because contract 1.7.0 declares no handoff.create command;
    5. press `刷新产物与交接`, `接受交接 <id>` -> state=accepted, then
       `消费交接 <id>` -> state=consumed with declared events persisted;
    6. clean restart: artifact and consumed handoff persist and render.

Outputs under `--evidence-dir` (default evidence/m3-d2/): report.json,
gate.json, screenshots/m3-d2-*.png, optional demo/*.mov recording.
"""
from __future__ import annotations

import argparse
import hashlib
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

ARTIFACT_NAME = "M3 D2 report"
ARTIFACT_TYPE = "doc"
WI_TITLE = "M3-D2 artifact handoff"
ITER_NAME = "Iteration 1"
REPO_NAME = "M3 D2 fixture repo"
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


class ArtifactHandoffDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report: dict[str, object] = {
            "scenario": "M3-D2-ARTIFACT-HANDOFF",
            "head": "",
            "steps": [],
            "screenshots": [],
        }
        self.rec_path = self.demo / "M3-D2-artifact-handoff-demo.mov"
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
        (self.logs / f"m3d2-fill-{safe}-dump.txt").write_text(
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

    def db_artifacts(self) -> list[tuple]:
        return [
            tuple(row)
            for row in self._query(
                "SELECT artifact_id, artifact_type, name, uri, version_no, "
                "content_hash, size_bytes, metadata_json FROM artifacts "
                "ORDER BY created_at, artifact_id"
            )
        ]

    def db_handoff(self, handoff_id: str) -> tuple[str, str | None, str | None] | None:
        rows = self._query(
            "SELECT state, accepted_at, consumed_at FROM handoffs WHERE handoff_id = ?",
            (handoff_id,),
        )
        if not rows:
            return None
        return (str(rows[0][0]), rows[0][1], rows[0][2])

    def db_event_count(self, event_type: str) -> int:
        rows = self._query(
            "SELECT COUNT(*) FROM events WHERE event_type = ?", (event_type,)
        )
        return int(rows[0][0]) if rows else 0

    def prepare_fixture_artifact(self) -> tuple[Path, str, int]:
        self.evidence.mkdir(parents=True, exist_ok=True)
        artifact = self.evidence / "fixture-artifact.md"
        content = "M3 D2 artifact body\n".encode("utf-8")
        artifact.write_bytes(content)
        digest = hashlib.sha256(content).hexdigest()
        return artifact, digest, len(content)

    def prepare_fixture_repo(self) -> tuple[Path, str]:
        repo = self.evidence / "fixture-repo"
        if repo.exists():
            shutil.rmtree(repo)
        repo.mkdir(parents=True, exist_ok=True)
        for args in (
            ["init", "-b", "main"],
            ["config", "user.email", "m3-d2@example.test"],
            ["config", "user.name", "M3 D2 Demo"],
        ):
            result = git(repo, *args)
            if result.returncode != 0:
                raise RuntimeError(f"git {args} failed: {result.stderr!r}")
        (repo / "README.md").write_text("M3 D2 handoff fixture\n", encoding="utf-8")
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
        print(f"M3-D2 artifact handoff demo | head={head}")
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
            artifact_path, artifact_hash, artifact_size = self.prepare_fixture_artifact()
            artifact_uri = str(artifact_path.resolve())
            self.report["artifact_uri"] = artifact_uri
            self.report["artifact_hash"] = artifact_hash
            proc, out, err = self.launch("m3d2")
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

            # --- register artifact through the real GUI -----------------
            if not self.press(pid, "产物与事件", 20):
                raise RuntimeError("could not navigate to 产物与事件")
            if not self.wait_for_token(pid, "登记产物", 20):
                raise RuntimeError("artifact page did not render")
            typed = self.fill_field(pid, "产物名称", ARTIFACT_NAME)
            typed = self.fill_field(pid, "产物路径", artifact_uri) and typed
            typed = self.fill_field(pid, "内容哈希", artifact_hash) and typed
            registered = typed and self.press_until(
                pid, "登记产物", lambda: len(self.db_artifacts()) == 1)
            rows = self.db_artifacts()
            artifact_id = str(rows[0][0]) if rows else ""
            if not self.step("artifact_register_gui",
                             registered and len(rows) == 1
                             and artifact_id.startswith("art-")
                             and rows[0][1] == ARTIFACT_TYPE
                             and str(rows[0][4]) == "1"
                             and str(rows[0][5]) == artifact_hash
                             and int(rows[0][6]) == artifact_size,
                             artifact_id=artifact_id or None,
                             version_no=rows[0][4] if rows else None,
                             size_bytes=rows[0][6] if rows else None):
                raise RuntimeError("artifact.register through GUI failed")
            self.report["artifact_id"] = artifact_id
            art_list = ipc("artifact.list", {}, "cid-m3d2-art-list")
            art_items = art_list.get("result", {}).get("items", [])
            art_get = ipc("artifact.get", {"id": artifact_id}, "cid-m3d2-art-get")
            art_typed = ipc("artifact.list", {"artifact_type": ARTIFACT_TYPE},
                            "cid-m3d2-art-list-type")
            if not self.step("artifact_list_get_ipc",
                             len(art_items) == 1
                             and art_items[0].get("artifact_id") == artifact_id
                             and art_get.get("result", {}).get("content_hash") == artifact_hash
                             and art_get["result"].get("uri") == artifact_uri
                             and len(art_typed.get("result", {}).get("items", [])) == 1):
                raise RuntimeError("artifact.list/get over real IPC failed")
            self.snap(pid, "m3-d2-artifact-registered.png")

            # --- open artifact through the real GUI button --------------
            def opened_in_ui() -> bool:
                return "state=opened artifact_id=" in self.dump(pid)

            opened = self.press_until(pid, f"打开产物 {artifact_id}", opened_in_ui)
            open_ipc = ipc("artifact.open", {"artifact_id": artifact_id},
                           "cid-m3d2-art-open")
            if not self.step("artifact_open_gui",
                             opened
                             and open_ipc.get("result", {}).get("state") == "opened"
                             and open_ipc["result"].get("message") == artifact_uri,
                             state=open_ipc.get("result", {}).get("state")):
                raise RuntimeError("artifact.open through GUI failed")
            # Tampered local file => real hash_mismatch over IPC.
            artifact_path.write_text("tampered body\n", encoding="utf-8")
            tampered = ipc("artifact.open", {"artifact_id": artifact_id},
                           "cid-m3d2-art-open-bad")
            if not self.step("artifact_open_detects_tamper",
                             tampered.get("result", {}).get("state") == "hash_mismatch"):
                raise RuntimeError("artifact.open did not detect a tampered file")
            artifact_path.write_text("M3 D2 artifact body\n", encoding="utf-8")
            self.snap(pid, "m3-d2-artifact-opened.png")

            # --- seed handoff fixture between two real node tasks -------
            fixture_repo, base_commit = self.prepare_fixture_repo()
            self.report["fixture_repo"] = str(fixture_repo)
            self.report["base_commit"] = base_commit
            repo_added = ipc("repository.add", {
                "project_id": "project-m0",
                "canonical_root": str(fixture_repo.resolve()),
                "name": REPO_NAME,
                "idempotency_key": "m3d2-repo-1",
            }, "cid-m3d2-repo")
            repo_id = str(repo_added.get("result", {}).get("repository_id") or "")
            wi = ipc("workItem.create", {
                "project_id": "project-m0",
                "title": WI_TITLE,
                "description": "M3 D2 handoff demo",
                "priority": "normal",
                "repository_id": repo_id,
                "idempotency_key": "m3d2-wi-1",
            }, "cid-m3d2-wi")
            work_item_id = str(wi.get("result", {}).get("work_item_id") or "")
            revision_id = str(wi.get("result", {}).get("current_revision_id") or "")
            iter_created = ipc("iteration.create", {
                "work_item_id": work_item_id,
                "work_item_revision_id": revision_id,
                "name": ITER_NAME,
                "goal": "artifact handoff",
                "exit_criteria": ["handoff consumed"],
                "idempotency_key": "m3d2-it-1",
            }, "cid-m3d2-it")
            iteration_id = str(iter_created.get("result", {}).get("iteration_id") or "")
            batch = ipc("developmentTask.createBatch", {
                "work_item_id": work_item_id,
                "iteration_id": iteration_id,
                "tasks": [
                    {
                        "task_key": "T-1",
                        "title": "Produce artifact",
                        "iteration_id": iteration_id,
                        "acceptance_criteria": ["artifact registered"],
                    },
                    {
                        "task_key": "T-2",
                        "title": "Consume artifact",
                        "iteration_id": iteration_id,
                        "acceptance_criteria": ["handoff consumed"],
                        "dependency_task_keys": ["T-1"],
                    },
                ],
                "idempotency_key": "m3d2-batch-1",
            }, "cid-m3d2-batch")
            task_ids = [str(value) for value in batch.get("result", {}).get("created_task_ids", [])]
            node_ids: list[str] = []
            for index, task_id in enumerate(task_ids):
                ws = ipc("workspace.create", {
                    "node_task_id": task_id,
                    "repository_id": repo_id,
                    "base_commit": base_commit,
                    "workspace_type": "git_worktree",
                    "idempotency_key": f"m3d2-ws-{index + 1}",
                }, f"cid-m3d2-ws-{index + 1}")
                if ws.get("result", {}).get("workspace_id"):
                    node_ids.append(f"nt-{task_id}")
            run_rows = self._query(
                "SELECT COUNT(DISTINCT workflow_run_id), COUNT(*) FROM node_tasks")
            handoff_id = "ho-" + hashlib.sha256(b"m3-d2-handoff-fixture").hexdigest()[:16]
            now_iso = time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime())
            seeded = False
            if len(node_ids) == 2:
                con = sqlite3.connect(str(m0_smoke.DB), timeout=10)
                try:
                    con.execute(
                        "INSERT INTO handoffs (handoff_id, source_node_task_id, "
                        "target_node_task_id, payload_json, state, created_at) "
                        "VALUES (?, ?, ?, ?, 'created', ?)",
                        (
                            handoff_id, node_ids[0], node_ids[1],
                            json.dumps({"summary": "M3 D2 handoff fixture",
                                        "artifact_id": artifact_id}),
                            now_iso,
                        ),
                    )
                    con.commit()
                    seeded = True
                finally:
                    con.close()
            seeded_row = self.db_handoff(handoff_id)
            if not self.step("seed_handoff_fixture",
                             seeded and seeded_row is not None
                             and seeded_row[0] == "created"
                             and bool(run_rows)
                             and int(run_rows[0][0]) == 1
                             and int(run_rows[0][1]) == 2,
                             handoff_id=handoff_id,
                             source_node_task_id=node_ids[0] if node_ids else None,
                             target_node_task_id=node_ids[1] if node_ids else None,
                             node_tasks=int(run_rows[0][1]) if run_rows else 0,
                             workflow_runs=int(run_rows[0][0]) if run_rows else 0):
                raise RuntimeError("handoff fixture could not be seeded")
            self.report["handoff_id"] = handoff_id
            self.report["source_node_task_id"] = node_ids[0]
            self.report["target_node_task_id"] = node_ids[1]

            # --- refresh + accept + consume through real GUI buttons ----
            refreshed = self.press_until(
                pid, "刷新产物与交接", lambda: handoff_id in self.dump(pid))
            if not refreshed:
                raise RuntimeError("handoff list did not refresh in the GUI")

            def accepted_in_db() -> bool:
                row = self.db_handoff(handoff_id)
                return row is not None and row[0] == "accepted" and row[1] is not None

            accepted = self.press_until(pid, f"接受交接 {handoff_id}", accepted_in_db)
            accepted_row = self.db_handoff(handoff_id)
            if not self.step("handoff_accept_gui",
                             accepted and accepted_row is not None
                             and accepted_row[0] == "accepted"
                             and accepted_row[1] is not None
                             and accepted_row[2] is None,
                             state=accepted_row[0] if accepted_row else None):
                raise RuntimeError("handoff.accept through GUI failed")
            self.snap(pid, "m3-d2-handoff-accepted.png")

            def consumed_in_db() -> bool:
                row = self.db_handoff(handoff_id)
                return row is not None and row[0] == "consumed" and row[2] is not None

            consumed = self.press_until(pid, f"消费交接 {handoff_id}", consumed_in_db)
            consumed_row = self.db_handoff(handoff_id)
            if not self.step("handoff_consume_gui",
                             consumed and consumed_row is not None
                             and consumed_row[0] == "consumed"
                             and consumed_row[1] is not None
                             and consumed_row[2] is not None,
                             state=consumed_row[0] if consumed_row else None):
                raise RuntimeError("handoff.consume through GUI failed")
            self.snap(pid, "m3-d2-handoff-consumed.png")

            ho_list = ipc("handoff.list", {"state": "consumed"}, "cid-m3d2-ho-list")
            ho_items = ho_list.get("result", {}).get("items", [])
            ho_get = ipc("handoff.get", {"id": handoff_id}, "cid-m3d2-ho-get")
            ho_node = ipc("handoff.list", {"node_task_id": node_ids[1]},
                          "cid-m3d2-ho-node")
            ho_view = ho_get.get("result", {})
            if not self.step("handoff_list_get_ipc",
                             len(ho_items) == 1
                             and ho_items[0].get("handoff_id") == handoff_id
                             and ho_list.get("result", {}).get("next_cursor") is None
                             and ho_view.get("state") == "consumed"
                             and ho_view.get("source_node_task_id") == node_ids[0]
                             and ho_view.get("target_node_task_id") == node_ids[1]
                             and ho_view.get("payload", {}).get("artifact_id") == artifact_id
                             and len(ho_node.get("result", {}).get("items", [])) == 1,
                             next_cursor=ho_items[0].get("next_cursor") if ho_items else None):
                raise RuntimeError("handoff.list/get over real IPC failed")

            # --- declared events + real rows ----------------------------
            event_counts = {
                name: self.db_event_count(name)
                for name in ("artifact.created", "handoff.state.changed")
            }
            if not self.step("events_persisted",
                             event_counts["artifact.created"] == 1
                             and event_counts["handoff.state.changed"] == 2,
                             events=event_counts):
                raise RuntimeError("declared M3 D2 events were not persisted")

            # --- clean restart ------------------------------------------
            exited, code = self.stop_clean(proc, out, err, graceful=True)
            self.step("clean_quit", exited and code == 0, exit_code=code)
            proc = out = err = None
            proc2, out2, err2 = self.launch("m3d2-restart")
            pid2 = proc2.pid
            if not self.wait_for_token(pid2, "AXWindow", 45):
                raise RuntimeError("client did not restart")
            self.sh([self.axctl, "front", str(pid2)])
            self.open_diagnostics(pid2)
            art_after = ipc("artifact.get", {"id": artifact_id}, "cid-m3d2-art-get2")
            art_list_after = ipc("artifact.list", {}, "cid-m3d2-art-list2")
            ho_after = ipc("handoff.get", {"id": handoff_id}, "cid-m3d2-ho-get2")
            persisted = (
                art_after.get("result", {}).get("artifact_id") == artifact_id
                and art_after["result"].get("content_hash") == artifact_hash
                and len(art_list_after.get("result", {}).get("items", [])) == 1
                and ho_after.get("result", {}).get("state") == "consumed"
                and ho_after["result"].get("payload", {}).get("artifact_id") == artifact_id
            )
            if not self.step("state_persists_after_restart", persisted,
                             artifact_state=art_after.get("result", {}).get("artifact_id"),
                             handoff_state=ho_after.get("result", {}).get("state")):
                raise RuntimeError("M3 D2 state did not persist across restart")
            if not self.press(pid2, "产物与事件", 20):
                raise RuntimeError("could not navigate to 产物与事件 after restart")
            self.wait_for_token(pid2, "产物列表（1）", 20)
            self.wait_for_token(pid2, "交接列表（1）", 20)
            self.snap(pid2, "m3-d2-after-restart.png")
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
                "scenario": "M3-D2-ARTIFACT-HANDOFF",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "artifact_register_gui": verdict("artifact_register_gui"),
                "artifact_list_get_ipc": verdict("artifact_list_get_ipc"),
                "artifact_open_gui": verdict("artifact_open_gui"),
                "artifact_open_detects_tamper": verdict("artifact_open_detects_tamper"),
                "seed_handoff_fixture": verdict("seed_handoff_fixture"),
                "handoff_accept_gui": verdict("handoff_accept_gui"),
                "handoff_consume_gui": verdict("handoff_consume_gui"),
                "handoff_list_get_ipc": verdict("handoff_list_get_ipc"),
                "events_persisted": verdict("events_persisted"),
                "state_persists_after_restart": verdict("state_persists_after_restart"),
                "artifact_id": self.report.get("artifact_id"),
                "handoff_id": self.report.get("handoff_id"),
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M3-D2 artifact handoff demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M3-D2 artifact handoff demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY))
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--no-record", action="store_true")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m3-d2"))
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    return ArtifactHandoffDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
