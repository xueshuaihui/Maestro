#!/usr/bin/env python3
"""Export sanitized Last IPC response and all AX-visible UI text from snapshots."""
import json
import pathlib
import re

EVID = pathlib.Path(__file__).resolve().parent.parent
LOGS = EVID / "logs"
RUNTIME = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop/runtime"
try:
    TOKEN = json.loads((RUNTIME / "daemon.json").read_text()).get("token", "")
except Exception:
    TOKEN = ""

KV_RE = re.compile(r"(?i)\b(token|secret|password|api_key|credential|authorization|bearer|private_reasoning)=([^\s,;]+)")
HEX32_RE = re.compile(r"(?<![0-9A-Za-z])[0-9a-fA-F]{32}(?![0-9A-Za-z])")


def sanitize(s):
    if not isinstance(s, str):
        s = json.dumps(s, ensure_ascii=False)
    if TOKEN:
        s = s.replace(TOKEN, "[REDACTED]")
    s = KV_RE.sub(lambda m: m.group(1) + "=[REDACTED]", s)
    return HEX32_RE.sub("[REDACTED_HEX]", s)


ipc_rows, text_rows = [], []
for p in sorted(LOGS.glob("snapshot-*.json")):
    s = json.loads(p.read_text())
    ipc = s.get("last_ipc_response")
    ipc_rows.append(json.dumps({
        "snapshot": p.name, "at": s.get("timestamp_utc"),
        "last_ipc_response": sanitize(ipc) if ipc is not None else None,
    }, ensure_ascii=False))
    for section_name in ("daemon_health", "build_runtime", "failure_injection", "database"):
        for value in (s.get(section_name) or {}).get("_values") or []:
            text_rows.append("%s\t%s\t%s" % (p.name, section_name, sanitize(value)))

(LOGS / "ui-last-ipc-responses.ndjson").write_text("\n".join(ipc_rows) + ("\n" if ipc_rows else ""))
(LOGS / "ui-visible-text.txt").write_text("\n".join(text_rows) + ("\n" if text_rows else ""))
print("ipc_rows=%d ui_text_lines=%d" % (len(ipc_rows), len(text_rows)))
