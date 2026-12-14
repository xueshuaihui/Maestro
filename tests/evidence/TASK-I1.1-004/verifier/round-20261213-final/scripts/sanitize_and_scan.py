#!/usr/bin/env python3
"""Sanitize the raw client/daemon logs and scan the evidence tree for secrets.

Nothing is removed except credential material: the daemon runtime token from
daemon.json / any log echo, home-directory paths in the client log, and any
bearer/API-key shaped string. Correlation ids, instance ids and cursors are
kept because they are the audit trail the report cites.
"""
import json
import pathlib
import re

EVID = pathlib.Path(__file__).resolve().parent.parent
LOGS = EVID / "logs"
HOME = str(pathlib.Path.home())

TOKEN_RE = re.compile(r"\b[0-9a-f]{32}\b")
BEARER_RE = re.compile(r"(?i)\b(bearer|authorization)\s*[:=]\s*\S+")
KEYLIKE_RE = re.compile(r"(?i)(sk-[A-Za-z0-9]{16,}|AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{20,})")


def sanitize(text):
    text = text.replace(HOME, "$HOME")
    text = BEARER_RE.sub(r"\1=[REDACTED]", text)
    text = KEYLIKE_RE.sub("[REDACTED]", text)
    return TOKEN_RE.sub("[REDACTED-32HEX]", text)


def main():
    raw = (LOGS / "client-stdout.raw.log").read_text(errors="replace")
    (LOGS / "client-stdout.sanitized.log").write_text(sanitize(raw))
    raw_err = (LOGS / "client-stderr.raw.log").read_text(errors="replace")
    (LOGS / "client-stderr.sanitized.log").write_text(sanitize(raw_err))
    daemon = "\n".join(l for l in raw.splitlines() if l.startswith("[maestro-daemon]"))
    (LOGS / "daemon-stdout.sanitized.log").write_text(sanitize(daemon) + "\n")

    # Rewrite the home-directory prefix out of every text artifact so the tree
    # carries no absolute user path; only credential shapes decide the verdict.
    for p in sorted(EVID.rglob("*")):
        if p.is_file() and p.suffix in (".log", ".json", ".ndjson"):
            try:
                text = p.read_text(errors="replace")
            except Exception:
                continue
            if HOME in text:
                p.write_text(text.replace(HOME, "$HOME"))

    patterns = {"token32": TOKEN_RE, "bearer": BEARER_RE, "keylike": KEYLIKE_RE}
    hits, files = {}, 0
    for p in sorted(EVID.rglob("*")):
        if not p.is_file() or p.name == "secret-scan.json":
            continue
        if p.suffix in (".png", ".jpg"):
            files += 1
            continue
        try:
            text = p.read_text(errors="replace")
        except Exception:
            continue
        files += 1
        for name, rx in patterns.items():
            for m in rx.finditer(text):
                hits.setdefault(str(p.relative_to(EVID)), []).append(
                    {"pattern": name, "match": m.group(0)[:40]})
    path_left = sum(1 for p in EVID.rglob("*")
                    if p.is_file() and p.suffix in (".log", ".json", ".ndjson")
                    and HOME in p.read_text(errors="replace"))
    report = {"files_scanned": files, "absolute_paths_left": path_left,
              "total_hits": sum(len(v) for v in hits.values()),
              "hits": hits, "patterns": list(patterns),
              "verdict": "PASS" if not hits else "FAIL"}
    (LOGS / "secret-scan.json").write_text(json.dumps(report, indent=2))
    print(json.dumps({"files": files, "hits": report["total_hits"],
                  "paths_left": path_left, "verdict": report["verdict"]}))


if __name__ == "__main__":
    main()
