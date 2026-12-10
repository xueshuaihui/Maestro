"""Validate the verifier round evidence: JSON parses, referenced files exist, UTF-8."""
import json
import os
import re
import sys

ROUND = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOKEN = re.compile(r"`([^`]+)`")
KNOWN_DIRS = ["", "screenshots", "uia", "scenarios", "process", "logs", "scripts", "archive"]

errors = []
json_count = 0
text_count = 0
for root, _dirs, files in os.walk(ROUND):
    for name in files:
        path = os.path.join(root, name)
        rel = os.path.relpath(path, ROUND).replace("\\", "/")
        if name.endswith(".json"):
            try:
                with open(path, "r", encoding="utf-8-sig") as fh:
                    json.load(fh)
                json_count += 1
            except Exception as exc:
                errors.append("JSON parse %s: %s" % (rel, exc))
        if name.endswith((".md", ".json", ".log", ".py", ".js", ".ps1", ".cmd", ".txt")):
            try:
                with open(path, "r", encoding="utf-8") as fh:
                    fh.read()
                text_count += 1
            except UnicodeDecodeError as exc:
                errors.append("UTF-8 %s: %s" % (rel, exc))

refs = set()
external = {"daemon.json", "maestro.db", "failure-injection.db"}
for name in sorted(os.listdir(ROUND)):
    if not name.endswith(".md"):
        continue
    text = open(os.path.join(ROUND, name), encoding="utf-8").read()
    for m in TOKEN.finditer(text):
        tok = m.group(1).strip()
        if not tok or tok.startswith(("http", "$", "C:", "git ", "python ")):
            continue
        if "*" in tok or " " in tok or "=" in tok or "→" in tok:
            continue
        if tok in external or tok.endswith((".md",)) and "/" not in tok:
            continue
        if tok.endswith("/") or "src-tauri/" in tok or ".." in tok:
            continue
        last = tok.rsplit("/", 1)[-1]
        if "." not in last:
            continue
        if "/" not in tok and not tok.endswith((".png", ".json", ".log")):
            continue
        refs.add(tok)

missing = []
for tok in sorted(refs):
    candidates = [os.path.join(ROUND, tok)]
    if "/" not in tok:
        candidates += [os.path.join(ROUND, d, tok) for d in KNOWN_DIRS if d]
    if not any(os.path.exists(c) for c in candidates):
        missing.append(tok)

print(json.dumps({
    "round": ROUND,
    "json_files_parsed": json_count,
    "text_files_utf8_clean": text_count,
    "referenced_paths": len(refs),
    "missing_references": missing,
    "errors": errors,
    "ok": not errors and not missing,
}, indent=1))
sys.exit(0 if not errors and not missing else 2)
