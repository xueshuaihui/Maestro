"""Convert verifier text evidence that was written as UTF-16LE (PowerShell redirection /
MSI verbose log) into UTF-8. Preserves a one-line note in place of the BOM."""
import os

ROUND = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGETS = [
    "logs/msi-install.log",
    "logs/tauri-build.log",
    "logs/pnpm-install.log",
    "logs/offset-before-backup-replay.json",
    "logs/offset-before-backup1.json",
    "logs/offset-before-migrate.json",
    "logs/offset-before-noop.json",
    "logs/offset-before-replay.json",
    "scenarios/B01-backup-probe.json",
]

converted = []
for rel in TARGETS:
    path = os.path.join(ROUND, rel)
    if not os.path.exists(path):
        continue
    with open(path, "rb") as fh:
        raw = fh.read()
    if raw.startswith(b"\xff\xfe"):
        text = raw.decode("utf-16-le", errors="replace")
        if text.startswith("\ufeff"):
            text = text[1:]
        with open(path, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)
        converted.append(rel)

# anything else that still starts with a BOM
for root, _dirs, files in os.walk(ROUND):
    for name in files:
        if not name.endswith((".json", ".log", ".md", ".py", ".js", ".ps1", ".cmd")):
            continue
        path = os.path.join(root, name)
        rel = os.path.relpath(path, ROUND).replace("\\", "/")
        if rel in converted:
            continue
        with open(path, "rb") as fh:
            head = fh.read(3)
        if head.startswith(b"\xef\xbb\xbf"):
            with open(path, "rb") as fh:
                body = fh.read()
            with open(path, "wb") as fh:
                fh.write(body[3:])
            converted.append(rel + " (UTF-8 BOM stripped)")

print("converted:", converted)
