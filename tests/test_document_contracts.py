"""Validate the document set and the machine-readable contracts.

Two independent jobs, both fail-closed:

1. Contracts: schema refs, duplicate ids, idempotency keys, the four
   contract-version carriers, the frozen counts, and the additive-only
   SystemStatus guard.
2. The local baseline: docs/ stays removed (product docs live in the Feishu
   wiki), .rules/ holds project rules, and prototype/web structure and HTML/JS
   syntax remain intact.

Document governance and the Feishu wiki mapping are enforced by
tests/test_rules_contract.py; historical retirement records are in the online
04 历史压缩总结 §6 (see .rules/README.md).
"""
from pathlib import Path
import hashlib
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
DOCS = ROOT / "docs"
errors = []


def fail(message):
    errors.append(message)


# ---------------------------------------------------------------- contracts
commands_doc = yaml.safe_load((ROOT / "contracts/commands.yaml").read_text(encoding="utf-8"))
events_doc = yaml.safe_load((ROOT / "contracts/events.yaml").read_text(encoding="utf-8"))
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
command_ids = [x.get("method") for x in commands]
event_ids = [x.get("event_type") for x in events]
for label, values in [("command", command_ids), ("event", event_ids)]:
    if len(values) != len(set(values)):
        fail(f"duplicate {label} identifiers")

for item in commands:
    resolve_schema_ref(item.get("params_schema"), item.get("method", "command"))
    resolve_schema_ref(item.get("result_schema"), item.get("method", "command"))

for item in events:
    resolve_schema_ref(item.get("payload_schema"), item.get("event_type", "event"))

# All four contract-version carriers must agree exactly.
command_version = str(commands_doc.get("contract_version", ""))
event_version = str(events_doc.get("contract_version", ""))
title = schema.get("title", "")
title_version = title.rsplit(" ", 1)[-1] if isinstance(title, str) else ""
if not (command_version == event_version == title_version):
    fail(
        "contract version carriers disagree: "
        f"commands={command_version!r} events={event_version!r} ipc_title={title_version!r}"
    )

# Every mutating command declares idempotency_required and its request schema
# really enforces the key, so the declaration and the schema cannot drift apart.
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
        f"four version carriers must agree on {EXPECTED_CONTRACT_VERSION}: "
        f"commands={command_version!r} events={event_version!r} "
        f"ipc_title={title_version!r} lib_assertion={lib_version!r}"
    )

BASELINE_SYSTEM_STATUS = {
    "daemon_state": "string",
    "db_state": "string",
    "active_runs": "integer",
    "scan_state": "string",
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
            continue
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
        fail(f"SystemStatus guard is vacuous: deleting {field} was not rejected")
mutated_pid = json.loads(json.dumps(schema))["$defs"]["SystemStatus"]
mutated_pid["properties"]["pid"] = {"type": "string"}
if not system_status_errors(mutated_pid, "negative-retype-pid"):
    fail("SystemStatus guard is vacuous: retyping pid as string was not rejected")
print("PASS: additive-only SystemStatus guard rejects deletions and pid retype")

if len(defs) != 262:
    fail(f"$defs count drifted: {len(defs)} != 262")
if len(commands) != 156:
    fail(f"command count drifted: {len(commands)} != 156")
if len(events) != 62:
    fail(f"event count drifted: {len(events)} != 62")

# ------------------------------------------------------------ document set
# 2026-12-28: the 6 product documents moved to the Feishu wiki and local docs/
# was removed. Rule-set governance (including the wiki target mapping and
# index/hash pair) is enforced by tests/test_rules_contract.py and
# scripts/rules_lifecycle.py --verify; CI anchors both.
if DOCS.exists():
    fail("local docs/ must stay removed (product docs are maintained in the Feishu wiki)")
if not (ROOT / ".rules" / "README.md").is_file():
    fail(".rules/README.md is missing (project-level rules)")

# Local links in the prototype README must resolve.
link_pattern = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
proto_readme = ROOT / "prototype/README.md"
if proto_readme.is_file():
    for raw in link_pattern.findall(proto_readme.read_text(encoding="utf-8")):
        target = raw.strip().split()[0].strip("<>")
        if not target or target.startswith(("http://", "https://", "mailto:", "#", "data:")):
            continue
        target = target.split("#", 1)[0].split("?", 1)[0]
        if target and not (proto_readme.parent / target).resolve().exists():
            fail(f"broken local link: {proto_readme.relative_to(ROOT)} -> {raw}")

# --------------------------------------------------------------- prototype
# 2026-12-28 baseline: the interaction reference is prototype/web (React/antd
# mock, design reference only). Guard its structural presence and HTML syntax;
# the production stack stays React 19 + antd 6 (docs/03 §6).


class BasicHTMLParser(HTMLParser):
    pass


proto_root = ROOT / "prototype"
for required in ("README.md", "web/index.html", "web/package.json", "web/src"):
    if not (proto_root / required).exists():
        fail(f"prototype/{required} is missing (interaction baseline)")
html_files = sorted((proto_root / "web").glob("*.html")) if (proto_root / "web").is_dir() else []
for html in html_files:
    content = html.read_text(encoding="utf-8")
    try:
        parser = BasicHTMLParser()
        parser.feed(content)
        parser.close()
    except Exception as exc:
        fail(f"HTML parse {html.name}: {exc}")
    if shutil.which("node"):
        for index, script in enumerate(re.findall(r"<script[^>]*>(.*?)</script>", content, re.S | re.I)):
            if not script.strip():
                continue  # module src= shells carry no inline script
            with tempfile.NamedTemporaryFile("w", suffix=".js", encoding="utf-8") as temp:
                temp.write(script)
                temp.flush()
                result = subprocess.run(["node", "--check", temp.name], text=True, capture_output=True)
                if result.returncode:
                    fail(f"JavaScript syntax {html.name} script {index}: {result.stderr.strip()}")

print(
    f"commands={len(commands)} events={len(events)} schema_defs={len(defs)} "
    f"prototype_html={len(html_files)}"
)
if errors:
    print(f"FAIL: {len(errors)} document contract errors")
    for error in errors:
        print(" -", error)
    sys.exit(1)
print("PASS: contracts (156/62/262, four version carriers) + online-docs local baseline "
      "(no docs/, .rules/ present) + prototype structure")
