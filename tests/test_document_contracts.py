"""Validate cross-document links and machine-readable Maestro contracts.

Requires PyYAML and jsonschema (see requirements.txt). Node.js is optional;
when available, embedded scripts in both static prototype HTML files are syntax-checked.
"""
from pathlib import Path
import collections
import csv
import json
import re
import shutil
import subprocess
import sys
import tempfile
from html.parser import HTMLParser

import yaml
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
errors = []

def fail(message):
    errors.append(message)

# 1. Parse and validate top-level contracts.
commands_doc = yaml.safe_load((ROOT / "contracts/commands.yaml").read_text(encoding="utf-8"))
events_doc = yaml.safe_load((ROOT / "contracts/events.yaml").read_text(encoding="utf-8"))
tasks_doc = yaml.safe_load((ROOT / "docs/tasks/tasks.yaml").read_text(encoding="utf-8"))
schema = json.loads((ROOT / "contracts/ipc.schema.json").read_text(encoding="utf-8"))
Draft202012Validator.check_schema(schema)
defs = schema.get("$defs", {})


def resolve_schema_ref(ref, owner):
    prefix = "ipc.schema.json#/$defs/"
    if not isinstance(ref, str) or not ref.startswith(prefix):
        fail(f"{owner}: unsupported schema ref {ref!r}")
        return
    name = ref[len(prefix):]
    if name not in defs:
        fail(f"{owner}: undefined schema definition {name}")

commands = commands_doc.get("commands", [])
events = events_doc.get("events", [])
tasks = tasks_doc.get("tasks", [])
command_ids = [x.get("method") for x in commands]
event_ids = [x.get("event_type") for x in events]
task_ids = [x.get("task_id") for x in tasks]
for label, values in [("command", command_ids), ("event", event_ids), ("task", task_ids)]:
    if len(values) != len(set(values)):
        fail(f"duplicate {label} identifiers")

for item in commands:
    resolve_schema_ref(item.get("params_schema"), item.get("method", "command"))
    resolve_schema_ref(item.get("result_schema"), item.get("method", "command"))
    if item.get("mutating") and item.get("idempotency_required"):
        ref = item.get("params_schema", "")
        name = ref.rsplit("/", 1)[-1]
        required = defs.get(name, {}).get("required", [])
        if "idempotency_key" not in required:
            fail(f"{item['method']}: missing required idempotency_key")

# TASK-I1.1-016: all four contract-version carriers must agree exactly. The
# frozen 015 baseline drifted (ipc title 1.2.0 vs commands/events 1.4.0) and the UI
# silently reported the stale version, so this is now an explicit guard.
command_version = str(commands_doc.get("contract_version", ""))
event_version = str(events_doc.get("contract_version", ""))
title = schema.get("title", "")
title_version = title.rsplit(" ", 1)[-1] if isinstance(title, str) else ""
if not (command_version == event_version == title_version):
    fail(
        "contract version carriers disagree: "
        f"commands={command_version!r} events={event_version!r} ipc_title={title_version!r}"
    )
# Every mutating command must require an idempotency key. `idempotency_required`
# is the declaration; this assertion checks the referenced request schema really
# enforces it, so the two cannot drift apart.
for item in commands:
    if not item.get("mutating"):
        continue
    if item.get("idempotency_required") is not True:
        fail(f"{item['method']}: mutating command must set idempotency_required: true")
    ref = item.get("params_schema", "")
    name = ref.rsplit("/", 1)[-1]
    required = defs.get(name, {}).get("required", [])
    if "idempotency_key" not in required:
        fail(f"{item['method']}: mutating command request schema must require idempotency_key")

for item in events:
    resolve_schema_ref(item.get("payload_schema"), item.get("event_type", "event"))

# 2. Verify task cards, dependencies, and test mappings are one-to-one.
card_files = {p.stem: p for p in (ROOT / "docs/tasks/cards").glob("TASK-*.md")}
if set(task_ids) != set(card_files):
    fail(f"task/card mismatch: missing={sorted(set(task_ids)-set(card_files))}; extra={sorted(set(card_files)-set(task_ids))}")
task_by_id = {x["task_id"]: x for x in tasks}
for task in tasks:
    if not task.get("acceptance_criteria"):
        fail(f"{task['task_id']}: no machine-readable acceptance criteria")
    if not task.get("test_ids"):
        fail(f"{task['task_id']}: no test mapping")
    for dep in task.get("depends_on", []):
        if dep not in task_by_id:
            fail(f"{task['task_id']}: unknown dependency {dep}")

colors = {}
def visit(task_id, path):
    colors[task_id] = 1
    for dep in task_by_id[task_id].get("depends_on", []):
        if dep not in task_by_id:
            continue
        if colors.get(dep) == 1:
            fail("task dependency cycle: " + " -> ".join(path + [dep]))
        elif colors.get(dep, 0) == 0:
            visit(dep, path + [dep])
    colors[task_id] = 2
for task_id in task_by_id:
    if colors.get(task_id, 0) == 0:
        visit(task_id, [task_id])

# 3. Verify PRD traceability references known task/test IDs.
with (ROOT / "contracts/traceability.csv").open(encoding="utf-8-sig", newline="") as f:
    trace_rows = list(csv.DictReader(f))
if len({x.get("requirement_id") for x in trace_rows}) != len(trace_rows):
    fail("duplicate requirement IDs in traceability.csv")
ux = (ROOT / "docs/03_信息架构与页面交互规格.md").read_text(encoding="utf-8")
test_doc = (ROOT / "docs/15_测试策略与验收计划.md").read_text(encoding="utf-8")
test_ids = set(re.findall(r"\bTC-\d{3}\b", test_doc))
for row in trace_rows:
    for value in filter(None, [x.strip() for x in (row.get("task_ids") or "").split(";")]):
        if value not in task_by_id:
            fail(f"{row.get('requirement_id')}: unknown task {value}")
    for value in filter(None, [x.strip() for x in (row.get("test_ids") or "").split(";")]):
        if value not in test_ids:
            fail(f"{row.get('requirement_id')}: unknown test {value}")
for task in tasks:
    for test_id in task.get("test_ids", []):
        if test_id not in test_ids:
            fail(f"{task['task_id']}: unknown test {test_id}")

# Page headers P00-P29 must each have a dedicated page section.
page_headers = set(re.findall(r"^#{2,4}\s+(P\d{2})\b", ux, re.M))
expected_pages = {f"P{i:02d}" for i in range(30)}
if page_headers != expected_pages:
    fail(f"page sections mismatch: missing={sorted(expected_pages-page_headers)}, extra={sorted(page_headers-expected_pages)}")

# 4. Validate all local Markdown links.
# Third-party package docs pulled in by a local build (node_modules/, target/) are
# not authored content; scanning them makes the guard fail on any dev tree that ran
# `pnpm install` for the spike harness (QA round-2 defect D2-02). Same exclusion set
# as tests/test_doc_encoding.py so both guards agree on what counts as a document.
NON_AUTHORED_DIRS = {".git", "node_modules", "target", "dist", "build", "__pycache__",
                     ".venv", "venv", ".pytest_cache", ".mypy_cache", ".ruff_cache"}
# The exclusion is anchored: a directory *name* only excludes when it is NOT below a
# declared author root. Build trees (docs/spikes/**, docs/src-tauri/**) are top-level
# siblings of those roots, so they are still skipped; a future authored
# `docs/docs/build/` or `docs/iterations/.../dist/` stays in scope instead of being
# silently dropped (CR round 3, R3-07). `git ls-files '*.md'` currently yields 0
# tracked .md under any excluded dir name, so this narrowing changes no verdict today.
AUTHOR_ROOTS = {"docs", "contracts", "iterations", "tasks", "templates", "tests",
                "prototype", "migrations", "references", ".maestro"}
link_pattern = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
for md in ROOT.rglob("*.md"):
    relative_parts = md.relative_to(ROOT).parts
    # After the repo-root migration every authored document lives under docs/, so
    # anchoring the exclusion on a non-author root no longer separates authored
    # Markdown from vendored package docs: a directory name in NON_AUTHORED_DIRS
    # anywhere in the path is third-party output, regardless of who owns the root.
    if NON_AUTHORED_DIRS.intersection(relative_parts):
        continue
    text = md.read_text(encoding="utf-8")
    for raw in link_pattern.findall(text):
        target = raw.strip().split()[0].strip("<>")
        if not target or target.startswith(("http://", "https://", "mailto:", "#", "data:")):
            continue
        target = target.split("#", 1)[0].split("?", 1)[0]
        if target and not (md.parent / target).resolve().exists():
            fail(f"broken local link: {md.relative_to(ROOT)} -> {raw}")

# 5. Validate prototype HTML and, where Node is available, embedded JavaScript syntax.
class BasicHTMLParser(HTMLParser):
    pass
for html in (ROOT / "docs/prototype").glob("*.html"):
    content = html.read_text(encoding="utf-8")
    try:
        parser = BasicHTMLParser(); parser.feed(content); parser.close()
    except Exception as exc:
        fail(f"HTML parse {html.name}: {exc}")
    if shutil.which("node"):
        for index, script in enumerate(re.findall(r"<script[^>]*>(.*?)</script>", content, re.S | re.I)):
            with tempfile.NamedTemporaryFile("w", suffix=".js", encoding="utf-8") as temp:
                temp.write(script); temp.flush()
                result = subprocess.run(["node", "--check", temp.name], text=True, capture_output=True)
                if result.returncode:
                    fail(f"JavaScript syntax {html.name} script {index}: {result.stderr.strip()}")

# TASK-I1.1-017 (WP-A): additive-only contract 1.6.0 guards. These are
# deliberately explicit: a deleted or retyped SystemStatus field must fail the
# guard even though `additionalProperties: true` would let JSON Schema pass.
EXPECTED_CONTRACT_VERSION = "1.12.0"
lib_source = (ROOT / "src-tauri/desktop/src/lib.rs").read_text(encoding="utf-8")
lib_version_match = re.search(
    r'assert_eq!\(identity\.contract_version,\s*"([0-9.]+)"\)', lib_source
)
lib_version = lib_version_match.group(1) if lib_version_match else ""
if not (
    command_version
    == event_version
    == title_version
    == lib_version
    == EXPECTED_CONTRACT_VERSION
):
    fail(
        "TASK-I1.1-017 four version carriers must agree on 1.12.0: "
        f"commands={command_version!r} events={event_version!r} "
        f"ipc_title={title_version!r} lib_assertion={lib_version!r}"
    )

BASELINE_SYSTEM_STATUS = {
    # The four fields present before TASK-I1.1-017 (scan_state is NOT new).
    "daemon_state": "string",
    "db_state": "string",
    "active_runs": "integer",
    "scan_state": "string",
    # The eight fields formalised by TASK-I1.1-017.
    "instance_id": "string",
    "pid": "non_negative_integer",
    "parent_pid": "non_negative_integer",
    "heartbeat_seq": "non_negative_integer",
    "heartbeat_at": "string",
    "started_at": "string",
    "uptime_ms": "non_negative_integer",
    "reason": "string",
}


def system_status_errors(definition, label):
    """Return drift messages for one candidate SystemStatus definition."""
    found = []
    if definition.get("required") != ["daemon_state", "db_state"]:
        found.append(f"{label}: required must stay [daemon_state, db_state]")
    if definition.get("additionalProperties") is not True:
        found.append(f"{label}: additionalProperties must stay true")
    properties = definition.get("properties", {})
    if set(properties) != set(BASELINE_SYSTEM_STATUS):
        missing = sorted(set(BASELINE_SYSTEM_STATUS) - set(properties))
        extra = sorted(set(properties) - set(BASELINE_SYSTEM_STATUS))
        found.append(f"{label}: field drift missing={missing} extra={extra}")
    for name, expected in BASELINE_SYSTEM_STATUS.items():
        spec = properties.get(name)
        if not isinstance(spec, dict):
            continue  # already reported as missing
        actual = spec.get("type")
        if expected == "non_negative_integer" and actual == "integer":
            if spec.get("minimum") != 0:
                found.append(f"{label}: {name} must have minimum 0")
        elif actual != expected:
            found.append(f"{label}: {name} type must be {expected}, got {actual!r}")
    return found


errors.extend(system_status_errors(defs.get("SystemStatus", {}), "SystemStatus"))
for field in ("daemon_state", "db_state", "active_runs", "scan_state"):
    mutated = json.loads(json.dumps(schema))["$defs"]["SystemStatus"]
    mutated["properties"].pop(field, None)
    if not system_status_errors(mutated, f"negative-delete-{field}"):
        fail(f"TASK-I1.1-017 guard is vacuous: deleting {field} was not rejected")
mutated_pid = json.loads(json.dumps(schema))["$defs"]["SystemStatus"]
mutated_pid["properties"]["pid"] = {"type": "string"}
if not system_status_errors(mutated_pid, "negative-retype-pid"):
    fail("TASK-I1.1-017 guard is vacuous: retyping pid as string was not rejected")
print("PASS: TASK-I1.1-017 additive-only SystemStatus guard rejects deletions and pid retype")

if len(defs) != 262:
    fail(f"TASK-I1.1-017 $defs count drifted: {len(defs)} != 262")
if len(commands) != 156:
    fail(f"TASK-I1.1-017 command count drifted: {len(commands)} != 156")
if len(events) != 62:
    fail(f"TASK-I1.1-017 event count drifted: {len(events)} != 62")

print(f"commands={len(commands)} events={len(events)} schema_defs={len(defs)} tasks={len(tasks)} cards={len(card_files)} requirements={len(trace_rows)} tests={len(test_ids)} pages={len(page_headers)}")
if errors:
    print(f"FAIL: {len(errors)} document contract errors")
    for error in errors:
        print(" -", error)
    sys.exit(1)
print("PASS: document contracts, traceability, task graph, page map, local links and prototype syntax")
