"""Git / main-branch collaboration contract.

2026-12-26 documentation reset (tag `docs-reset-pre`): the protocol documents
(docs/29, docs/30, docs/45), the iteration charters (docs/iterations/**) and the
task registry / cards (docs/tasks/**) were retired together with the old
documentation tree.  This guard therefore keeps every assertion it can still
evaluate and *counts* what it can no longer see, instead of crashing or reporting
a silent pass.
"""
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
TAG = "docs-reset-pre"

EVALUATED = 0
OFFLINE = []


def check(cond, label):
    global EVALUATED
    assert cond, label
    EVALUATED += 1


def tokens_in(rel, tokens, extra=()):
    path = ROOT / rel
    if not path.is_file():
        OFFLINE.append(rel)
        return None
    text = path.read_text(encoding="utf-8")
    for token in tokens:
        check(token.lower() in text.lower(), f"{rel}: missing token {token!r}")
    for token in extra:
        check(token in text, f"{rel}: missing phrase {token!r}")
    return text


check((ROOT / "AGENT_EXECUTION_GUIDE.md").is_file(), "AGENT_EXECUTION_GUIDE.md must stay in the repo")

tokens_in(
    "docs/29_Git原生跨机器多Agent协作协议.md",
    ["origin/main", "fast-forward", "Main State Update PR", "远程 main", "Lease", "fencing"],
    ["不再使用独立 `maestro-control`"],
)
tokens_in("docs/30_公共研发计划与Agent执行约束.md", ["origin/main"])
tokens_in(
    "docs/45_主分支任务领取与完成状态闭环规范.md",
    ["ready", "claimed", "completed", "claim_id", "claim_epoch", "origin/main", "Merge SHA",
     "feature branch", "下一项"],
    ["Main State Update PR"],
)

registry_path = ROOT / "docs/tasks/tasks.yaml"
if registry_path.is_file():
    raw = yaml.safe_load(registry_path.read_text(encoding="utf-8"))
    tasks = raw["tasks"]
    ids = [t["task_id"] for t in tasks]
    check(len(ids) == len(set(ids)), "duplicate task IDs")
    for item in tasks:
        for dep in item.get("depends_on", []):
            check(dep in ids, f"{item['task_id']}: unknown dependency {dep}")
        if (ROOT / "docs/tasks/cards").is_dir():
            check((ROOT / "docs/tasks/cards" / f"{item['task_id']}.md").is_file(),
                  f"missing task card {item['task_id']}")
else:
    OFFLINE.append("docs/tasks/tasks.yaml (+ docs/tasks/cards/**)")

if OFFLINE:
    print("OFFLINE: retired by the 2026-12-26 documentation reset "
          f"(recover with `git show {TAG}:<path>`) -> {', '.join(OFFLINE)}")
print(f"PASS: git collaboration contract, {EVALUATED} checks evaluated, "
      f"{len(OFFLINE)} sources offline")
