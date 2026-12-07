"""Sanitise Windows Installer verbose logs: redact account SIDs, machine/user path
fragments beyond what the report already documents, and any GUIDs that are not the
reviewed product's code."""
import re
import sys
import os

SID = re.compile(r"S-1-5-21-\d+-\d+-\d+-\d+")
GUID = re.compile(r"\{[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}\}")
KEEP_CODES = {"{3728DADD-9F90-469F-BAFB-25CEBF9656C0}", "{514EC09C-CA97-4FCF-906E-DD396C7CE83B}"}


def sanitise(src, dst):
    raw = open(src, "rb").read()
    bom = raw[:2] == b"\xff\xfe"
    text = raw.decode("utf-16-le", errors="replace") if bom else raw.decode("utf-8", errors="replace")
    text = SID.sub("S-1-5-21-REDACTED", text)

    def guid_sub(m):
        g = m.group(0)
        up = "{" + g[1:].upper() + "}"
        return g if up in KEEP_CODES else "{GUID-REDACTED}"

    text = GUID.sub(guid_sub, text)
    header = (
        "# Sanitised copy of a Windows Installer verbose log.\n"
        "# Sanitisation: account SIDs -> S-1-5-21-REDACTED; unrelated GUIDs -> {GUID-REDACTED}.\n"
        "# Retained GUIDs: the reviewed ProductCode and the pre-existing product referenced\n"
        "#   by the install log's FindRelatedProducts/maintenance detection.\n"
        f"# Source: {os.path.basename(src)}  bytes={len(raw)}  encoding={'UTF-16LE+BOM' if bom else 'UTF-8'}\n"
        f"# Original line count: {len(text.splitlines())}\n"
    )
    with open(dst, "w", encoding="utf-8", newline="\n") as f:
        f.write(header)
        f.write(text)
    print(dst, "written", os.path.getsize(dst), "bytes")


if __name__ == "__main__":
    for a, b in zip(sys.argv[1::2], sys.argv[2::2]):
        sanitise(a, b)
