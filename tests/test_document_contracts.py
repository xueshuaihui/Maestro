"""Validate the rebuilt document set and the machine-readable contracts.

Two independent jobs, both fail-closed:

1. Contracts (unchanged in spirit from the pre-reset guard): schema refs,
   duplicate ids, idempotency keys, the four contract-version carriers, the
   frozen counts, and the additive-only SystemStatus guard.
2. The document set: exactly 14 flat files under docs/ (README + 00..12), each
   with its required sections, three-state markers, resolvable local links, and
   an index/hash pair (FILE_INDEX.txt, SHA256SUMS.txt) that matches the tree.

The old task registry (docs/tasks/tasks.yaml), task cards, page map and
traceability cross-check are gone with docs/ and cases/ (see docs/11).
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
# README.md + 00..12 = 14 flat files. The set is closed: adding a file means
# editing this tuple and docs/README.md together.
EXPECTED_DOCS = [
    "README.md",
    "00_项目现状.md",
    "01_产品范围与目标.md",
    "02_领域模型与状态机.md",
    "03_系统架构.md",
    "04_开工两式交互.md",
    "05_执行器与工具选择.md",
    "06_会话与工种协作.md",
    "07_知识沉淀.md",
    "08_数据模型与迁移.md",
    "09_契约与接口.md",
    "10_迭代计划与验收.md",
    "11_历史与决策记录.md",
    "12_开发交接清单.md",
]
INDEX_FILES = ["FILE_INDEX.txt", "SHA256SUMS.txt"]

actual_md = sorted(p.name for p in DOCS.glob("*.md"))
if actual_md != sorted(EXPECTED_DOCS):
    missing = sorted(set(EXPECTED_DOCS) - set(actual_md))
    extra = sorted(set(actual_md) - set(EXPECTED_DOCS))
    fail(f"docs/ set mismatch: missing={missing} extra={extra}")
for sub in ("spikes", "iterations", "tasks", "prototype", "archive"):
    if (DOCS / sub).exists():
        fail(f"docs/{sub}/ must not exist (flat 14-file set)")

# Every numbered document must keep its headline sections, so a document cannot
# be silently gutted to a stub that still passes "file exists".
REQUIRED_SECTIONS = {
    "00_项目现状.md": ["一句话", "实测", "三态", "守卫", "待拍板"],
    "01_产品范围与目标.md": ["为谁做", "不做", "版本目标", "硬口径", "成功", "取舍"],
    "02_领域模型与状态机.md": ["实体关系", "状态机", "不变量"],
    "03_系统架构.md": ["进程模型", "crate", "IPC", "数据层", "前端", "债"],
    "04_开工两式交互.md": ["一句话口径", "两式", "草案", "四检", "撤回"],
    "05_执行器与工具选择.md": ["定义", "目录", "解析顺序", "解释", "不许开工"],
    "06_会话与工种协作.md": ["两层会话", "按需", "host", "封存", "交接"],
    "07_知识沉淀.md": ["两库", "状态机", "候选", "过期", "ContextPack"],
    "08_数据模型与迁移.md": ["数字", "迁移链", "分级", "迁移纪律"],
    "09_契约与接口.md": ["契约版本", "方法分布", "覆盖率", "幂等", "加一个方法"],
    "10_迭代计划与验收.md": ["迭代切分", "验收清单", "守卫矩阵", "用例库"],
    "11_历史与决策记录.md": ["版本演进", "ADR", "新增的决策", "教训", "删除记录"],
    "12_开发交接清单.md": ["怎么用", "需求清单", "空单元格", "复核"],
}
MARKERS = ("[已实现]", "[仅设计]", "[待定]")
texts = {}
for name in EXPECTED_DOCS:
    path = DOCS / name
    if not path.is_file():
        continue
    text = path.read_text(encoding="utf-8")
    texts[name] = text
    if not text.strip():
        fail(f"{name}: empty document")
    if not text.startswith("# "):
        fail(f"{name}: must start with a level-1 heading")
    headings = re.findall(r"^##\s+(.+)$", text, re.M)
    if len(headings) < 3:
        fail(f"{name}: fewer than 3 level-2 sections ({len(headings)})")
    for needle in REQUIRED_SECTIONS.get(name, []):
        if needle not in text:
            fail(f"{name}: missing required section keyword {needle!r}")
    if name == "README.md":
        continue
    present = [m for m in MARKERS if m in text]
    if not present:
        fail(f"{name}: no three-state marker ({'/'.join(MARKERS)})")
if "00_项目现状.md" in texts:
    absent = [m for m in MARKERS if m not in texts["00_项目现状.md"]]
    if absent:
        fail(f"00_项目现状.md must carry all three markers; missing {absent}")

# Local links inside the document set and the prototype README must resolve.
link_pattern = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
link_scope = [DOCS / n for n in EXPECTED_DOCS if (DOCS / n).is_file()]
proto_readme = ROOT / "prototype/README.md"
if proto_readme.is_file():
    link_scope.append(proto_readme)
for md in link_scope:
    text = md.read_text(encoding="utf-8")
    for raw in link_pattern.findall(text):
        target = raw.strip().split()[0].strip("<>")
        if not target or target.startswith(("http://", "https://", "mailto:", "#", "data:")):
            continue
        target = target.split("#", 1)[0].split("?", 1)[0]
        if target and not (md.parent / target).resolve().exists():
            fail(f"broken local link: {md.relative_to(ROOT)} -> {raw}")

# The index pair must describe exactly the document set.
index_path = DOCS / "FILE_INDEX.txt"
sums_path = DOCS / "SHA256SUMS.txt"
if not index_path.is_file():
    fail("docs/FILE_INDEX.txt is missing")
else:
    index_text = index_path.read_text(encoding="utf-8")
    listed = [
        line.strip()
        for line in index_text.splitlines()
        if line.strip() and not line.startswith("#") and not line.startswith("File count:")
    ]
    count_match = re.search(r"^File count:\s*(\d+)$", index_text, re.M)
    if not count_match:
        fail("docs/FILE_INDEX.txt is missing the 'File count: N' line")
    elif int(count_match.group(1)) != len(listed):
        fail(
            f"docs/FILE_INDEX.txt declares {count_match.group(1)} files but lists {len(listed)}"
        )
    if sorted(listed) != sorted(EXPECTED_DOCS):
        fail("docs/FILE_INDEX.txt does not list exactly the document set")
    if listed != sorted(listed, key=lambda p: (p.count("/"), p)):
        fail("docs/FILE_INDEX.txt is not sorted by (depth, path)")

if not sums_path.is_file():
    fail("docs/SHA256SUMS.txt is missing")
else:
    declared = {}
    for line in sums_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        parts = line.split("  ", 1)
        if len(parts) != 2:
            fail(f"docs/SHA256SUMS.txt: malformed line {line!r}")
            continue
        digest, rel = parts
        declared[rel] = digest
    if sorted(declared) != sorted(EXPECTED_DOCS):
        fail("docs/SHA256SUMS.txt does not cover exactly the document set")
    for rel, digest in declared.items():
        path = DOCS / rel
        if not path.is_file():
            continue
        actual = hashlib.sha256(path.read_bytes()).hexdigest()
        if actual != digest:
            fail(f"docs/SHA256SUMS.txt: stale hash for {rel}")
extra_files = sorted(
    p.name for p in DOCS.iterdir() if p.is_file() and p.name not in EXPECTED_DOCS + INDEX_FILES
)
if extra_files:
    fail(f"docs/ contains unexpected files: {extra_files}")

# --------------------------------------------------------------- prototype


class BasicHTMLParser(HTMLParser):
    pass


html_files = sorted((ROOT / "prototype").glob("*.html"))
if not html_files:
    fail("prototype/*.html is missing")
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
            with tempfile.NamedTemporaryFile("w", suffix=".js", encoding="utf-8") as temp:
                temp.write(script)
                temp.flush()
                result = subprocess.run(["node", "--check", temp.name], text=True, capture_output=True)
                if result.returncode:
                    fail(f"JavaScript syntax {html.name} script {index}: {result.stderr.strip()}")

print(
    f"commands={len(commands)} events={len(events)} schema_defs={len(defs)} "
    f"docs={len(texts)} prototype_html={len(html_files)}"
)
if errors:
    print(f"FAIL: {len(errors)} document contract errors")
    for error in errors:
        print(" -", error)
    sys.exit(1)
print("PASS: contracts (156/62/262, four version carriers) + flat 14-file document set, "
      "sections, three-state markers, local links, index/hash pair, prototype syntax")
