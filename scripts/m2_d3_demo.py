#!/usr/bin/env python3
"""M2-D3 demo: minimal workflow template library on the real desktop client.

Through the real `maestro-desktop` GUI on an isolated fresh database (the real
DB is backed up and restored in `finally`):

    1. migrate via Diagnostics;
    2. 工作流库: submit an invalid graph (edge to unknown node) -> real
       workflow.create rejection, no rows written;
    3. submit a valid 2-node / 1-edge graph -> workflow.create draft ->
       real `workflow_nodes` / `workflow_edges` rows;
    4. verify `workflow.list` / `workflow.get` over direct loopback IPC;
    5. 校验 button -> real `workflow.validate` returns valid=true;
    6. 发布 button -> real `workflow.publish` + `asset.version.published`;
    7. clean restart: workflow stays published and still validates.

Outputs under `--evidence-dir` (default evidence/m2-d3/): report.json,
gate.json, screenshots/m2-d3-*.png, optional demo/*.mov recording.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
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

WF_NAME = "M2-D3 Delivery Flow"
WF_NODES_OK = "plan:agent_task,review:human_task"
WF_EDGES_OK = "plan>review"
WF_NODES_BAD = "plan:agent_task"
WF_EDGES_BAD = "plan>missing"
EXPECT_BAD = "edges reference an unknown node_key"
EXPECT_CREATED = "state=WORKFLOW_CREATED"
EXPECT_VALID = "state=WORKFLOW_VALID valid=true errors=0 warnings=0"
EXPECT_PUBLISHED = "state=WORKFLOW_PUBLISHED"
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


class WorkflowDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report: dict[str, object] = {
            "scenario": "M2-D3-WORKFLOW-LIBRARY",
            "head": "",
            "steps": [],
            "screenshots": [],
        }
        self.rec_path = self.demo / "M2-D3-workflow-library-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None

    def replace_into(self, pid: int, label: str, text: str, attempts: int = 3) -> bool:
        for attempt in range(attempts):
            self.activate(pid)
            if attempt > 0:
                self.click_text(pid, label)
                time.sleep(0.3)
            self.press(pid, label, 15)
            time.sleep(0.5)
            self.sh([self.keyctl, "clear"])
            time.sleep(0.3)
            kt = self.sh([self.keyctl, "type", text])
            time.sleep(0.5)
            if text in self.dump(pid):
                return True
            print(f"  [debug] replace_into label={label!r} attempt={attempt} "
                  f"keyctl_rc={kt.returncode} err={kt.stderr.strip()!r}", flush=True)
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

    def _query(self, sql: str, params: tuple[object, ...] = ()) -> list[tuple]:
        if not m0_smoke.DB.exists():
            return []
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            return con.execute(sql, params).fetchall()
        finally:
            con.close()

    def db_workflows(self) -> list[tuple[str, str, str]]:
        return [
            (row[0], row[1], row[2])
            for row in self._query(
                "SELECT workflow_id, name, status FROM workflow_definitions ORDER BY created_at"
            )
        ]

    def db_nodes(self, version_id: str) -> list[tuple[str, str]]:
        return [
            (row[0], row[1])
            for row in self._query(
                "SELECT node_key, node_type FROM workflow_nodes "
                "WHERE workflow_version_id = ? ORDER BY node_key",
                (version_id,),
            )
        ]

    def db_edges(self, version_id: str) -> list[tuple[str, str]]:
        return [
            (row[0], row[1])
            for row in self._query(
                "SELECT from_node_key, to_node_key FROM workflow_edges "
                "WHERE workflow_version_id = ?",
                (version_id,),
            )
        ]

    def db_events(self, event_type: str) -> list[str]:
        return [
            str(row[0])
            for row in self._query(
                "SELECT payload_json FROM events WHERE event_type = ? ORDER BY cursor",
                (event_type,),
            )
        ]

    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M2-D3 workflow library demo | head={head}")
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
            proc, out, err = self.launch("m2d3")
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

            if not self.press(pid, "工作流库", 20):
                raise RuntimeError("could not navigate to 工作流库")
            page_visible = (self.wait_for_token(pid, "新建工作流草稿", 20)
                            and self.wait_for_token(pid, "工作流列表（0）", 20))
            if not self.step("workflow_page_visible", page_visible):
                raise RuntimeError("workflow page did not render or list not empty")

            # Invalid graph first: real rejection leaves zero rows.
            typed_name = self.type_into(pid, "工作流名称", WF_NAME)
            typed_nodes = self.type_into(pid, "工作流节点", WF_NODES_BAD)
            typed_edges = self.type_into(pid, "工作流边", WF_EDGES_BAD)
            if not self.step("workflow_form_inputs_visible",
                             typed_name and typed_nodes and typed_edges):
                raise RuntimeError("workflow form inputs missing")
            rejected_gui = self.press(pid, "新建工作流", 20) and self.wait_for_token(
                pid, EXPECT_BAD, 20)
            rejected_kept_empty = len(self.db_workflows()) == 0
            if not self.step("invalid_graph_rejected_gui",
                             rejected_gui and rejected_kept_empty,
                             workflows=len(self.db_workflows())):
                raise RuntimeError("invalid workflow graph was not rejected")
            self.snap(pid, "m2-d3-invalid-rejected.png")

            # Fix the graph through the real form and create the draft.
            fixed_nodes = self.replace_into(pid, "工作流节点", WF_NODES_OK)
            fixed_edges = self.replace_into(pid, "工作流边", WF_EDGES_OK)
            created_gui = (fixed_nodes and fixed_edges
                           and self.press(pid, "新建工作流", 20)
                           and self.wait_for_token(pid, EXPECT_CREATED, 25))
            workflows = self.db_workflows()
            wf_row = next((r for r in workflows if r[1] == WF_NAME), None)
            workflow_id = str(wf_row[0]) if wf_row else ""
            versions = self._query(
                "SELECT workflow_version_id FROM workflow_versions WHERE workflow_id = ?",
                (workflow_id,),
            )
            version_id = str(versions[0][0]) if versions else ""
            nodes = self.db_nodes(version_id) if version_id else []
            edges = self.db_edges(version_id) if version_id else []
            if not self.step("workflow_create_gui",
                             created_gui and wf_row is not None and wf_row[2] == "draft"
                             and nodes == [("plan", "agent_task"), ("review", "human_task")]
                             and edges == [("plan", "review")],
                             workflow_id=workflow_id or None,
                             status=wf_row[2] if wf_row else None,
                             nodes=[list(n) for n in nodes],
                             edges=[list(e) for e in edges]):
                raise RuntimeError("workflow.create through GUI failed")
            self.report["workflow_id"] = workflow_id
            self.report["version_id"] = version_id
            self.snap(pid, "m2-d3-workflow-created.png")

            wf_list = ipc("workflow.list", {}, "cid-m2d3-list")
            wf_items = wf_list.get("result", {}).get("items", [])
            wf_got = ipc("workflow.get", {"id": workflow_id}, "cid-m2d3-get")
            wf_valid_ipc = ipc("workflow.validate", {"id": workflow_id}, "cid-m2d3-val")
            if not self.step("workflow_list_get_validate_ipc",
                             any(item.get("asset_id") == workflow_id for item in wf_items)
                             and wf_got.get("result", {}).get("asset_id") == workflow_id
                             and wf_valid_ipc.get("result", {}).get("valid") is True,
                             items=len(wf_items),
                             status=wf_got.get("result", {}).get("status"),
                             valid=wf_valid_ipc.get("result", {}).get("valid")):
                raise RuntimeError("workflow list/get/validate over real IPC failed")

            validated_gui = self.press(pid, "校 验", 20) and self.wait_for_token(
                pid, EXPECT_VALID, 25)
            if not self.step("workflow_validate_gui", validated_gui):
                raise RuntimeError("workflow.validate through GUI failed")

            published_gui = self.press(pid, "发 布", 20) and self.wait_for_token(
                pid, EXPECT_PUBLISHED, 25)
            workflows2 = self.db_workflows()
            wf_row2 = next((r for r in workflows2 if r[0] == workflow_id), None)
            events = self.db_events("asset.version.published")
            if not self.step("workflow_publish_gui",
                             published_gui and wf_row2 is not None
                             and wf_row2[2] == "published",
                             status=wf_row2[2] if wf_row2 else None,
                             publish_events=len(events)):
                raise RuntimeError("workflow.publish through GUI failed")
            event_has_wf = any(workflow_id in str(payload) for payload in events)
            if not self.step("publish_event_persisted",
                             event_has_wf and len(events) >= 1, events=len(events)):
                raise RuntimeError("asset.version.published event missing")
            self.snap(pid, "m2-d3-workflow-published.png")

            exited, code = self.stop_clean(proc, out, err, graceful=True)
            self.step("clean_quit", exited and code == 0, exit_code=code)
            proc = out = err = None
            proc2, out2, err2 = self.launch("m2d3-restart")
            pid2 = proc2.pid
            if not self.wait_for_token(pid2, "AXWindow", 45):
                raise RuntimeError("client did not restart")
            self.sh([self.axctl, "front", str(pid2)])
            self.open_diagnostics(pid2)
            wf_after = ipc("workflow.get", {"id": workflow_id}, "cid-m2d3-get2")
            wf_val_after = ipc("workflow.validate", {"id": workflow_id}, "cid-m2d3-val2")
            persisted = (wf_after.get("result", {}).get("status") == "published"
                         and wf_val_after.get("result", {}).get("valid") is True)
            if not self.step("workflow_persists_after_restart", persisted,
                             status=wf_after.get("result", {}).get("status"),
                             valid=wf_val_after.get("result", {}).get("valid")):
                raise RuntimeError("workflow did not persist across restart")
            if not self.press(pid2, "工作流库", 20):
                raise RuntimeError("could not navigate to 工作流库 after restart")
            self.wait_for_token(pid2, "工作流列表（1）", 20)
            self.snap(pid2, "m2-d3-after-restart.png")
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
                "scenario": "M2-D3-WORKFLOW-LIBRARY",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "invalid_graph_rejected_gui": verdict("invalid_graph_rejected_gui"),
                "workflow_create_gui": verdict("workflow_create_gui"),
                "workflow_list_get_validate_ipc": verdict("workflow_list_get_validate_ipc"),
                "workflow_validate_gui": verdict("workflow_validate_gui"),
                "workflow_publish_gui": verdict("workflow_publish_gui"),
                "publish_event_persisted": verdict("publish_event_persisted"),
                "workflow_persists_after_restart": verdict("workflow_persists_after_restart"),
                "workflow_id": self.report.get("workflow_id"),
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M2-D3 workflow library demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M2-D3 workflow library demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY))
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--no-record", action="store_true")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m2-d3"))
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    return WorkflowDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
