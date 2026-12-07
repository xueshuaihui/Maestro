"""Independent probes: hashes, embedded commit, install/uninstall logs, file inventory.

Read-only. Writes JSON/derived text into the same evidence dir.
"""
import hashlib
import json
import os
import sys
import time

WT = r"C:\Users\xuesh\.maestro\worktrees\maestro-i1.1-014"
EV = os.path.join(WT, r"docs\iterations\i1.1\TASK-I1.1-014\evidence")
SCRIPTS = os.path.join(EV, "e2e", "scripts")
MSI = os.path.join(WT, r"src-tauri\desktop\target\release\bundle\msi\Maestro Desktop Client_0.1.0_x64_en-US.msi")
BUILD_EXE = os.path.join(WT, r"src-tauri\desktop\target\release\maestro-desktop.exe")
INST_DIR = r"C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client"
INST_EXE = os.path.join(INST_DIR, "maestro-desktop.exe")
HEAD = b"3470a85d44f3463fb745a06ea61b7d04d9bb827a"
INSTALL_LOG = r"C:\Users\xuesh\maestro-msi-014-peruser.log"


def sha256(path):
    h = hashlib.sha256()
    n = 0
    with open(path, "rb") as f:
        while True:
            b = f.read(1 << 20)
            if not b:
                break
            n += len(b)
            h.update(b)
    return h.hexdigest(), n


def commit_offsets(path):
    with open(path, "rb") as f:
        data = f.read()
    out = []
    start = 0
    while True:
        i = data.find(HEAD, start)
        if i < 0:
            break
        out.append(i)
        start = i + 1
    return out, len(data)


def log_facts(path):
    raw = open(path, "rb").read()
    bom = raw[:2] == b"\xff\xfe"
    text = raw.decode("utf-16-le", errors="replace") if bom else raw.decode("utf-8", errors="replace")
    lines = text.splitlines()
    keys = [
        "Installation completed successfully",
        "MainEngineThread is returning",
        "Error 1925",
        "Product: ",
        "Return value 3",
        "Windows Installer installed the product",
        "per-user",
        "ALLUSERS",
    ]
    hits = []
    for idx, ln in enumerate(lines):
        if any(k in ln for k in keys):
            hits.append({"line_no": idx + 1, "text": ln.strip()[:400]})
    return {
        "path": path,
        "raw_bytes": len(raw),
        "encoding": "UTF-16LE with BOM" if bom else "UTF-8",
        "line_count": len(lines),
        "first_line": lines[0][:200] if lines else "",
        "last_5_lines": [l.strip()[:300] for l in lines[-5:]],
        "key_hits": hits[:60],
        "key_hit_count": len(hits),
    }


def main():
    res = {"generated_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}

    res["msi"] = {"path": MSI, "exists": os.path.exists(MSI)}
    if res["msi"]["exists"]:
        h, n = sha256(MSI)
        res["msi"].update({"sha256": h, "bytes": n, "mtime_utc": time.strftime(
            "%Y-%m-%dT%H:%M:%SZ", time.gmtime(os.path.getmtime(MSI)))})

    res["build_exe"] = {"path": BUILD_EXE, "exists": os.path.exists(BUILD_EXE)}
    if res["build_exe"]["exists"]:
        h, n = sha256(BUILD_EXE)
        offs, _ = commit_offsets(BUILD_EXE)
        res["build_exe"].update({"sha256": h, "bytes": n, "embedded_head_offsets": offs})

    res["installed_exe"] = {"path": INST_EXE, "exists": os.path.exists(INST_EXE)}
    if res["installed_exe"]["exists"]:
        h, n = sha256(INST_EXE)
        offs, size = commit_offsets(INST_EXE)
        res["installed_exe"].update({"sha256": h, "bytes": n, "file_size": size,
                                     "embedded_head_offsets": offs})
        # context around the embedded offset (offset table + neighbours)
        with open(INST_EXE, "rb") as f:
            data = f.read()
        if offs:
            o = offs[0]
            res["installed_exe"]["context_hex"] = data[max(0, o - 16):o + 40].hex()
            res["installed_exe"]["context_ascii"] = data[max(0, o - 48):o + 60].decode(
                "latin-1")
        # tauri bundle-patched marker
        res["installed_exe"]["contains_patching_marker"] = (
            b"Patching with bundle type information" in data)

    res["install_dir_inventory"] = []
    if os.path.isdir(INST_DIR):
        for name in sorted(os.listdir(INST_DIR)):
            p = os.path.join(INST_DIR, name)
            st = os.stat(p)
            ent = {"name": name, "bytes": st.st_size,
                   "mtime_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(st.st_mtime))}
            if os.path.isfile(p) and st.st_size > 0 and name.endswith((".exe", ".dll")):
                ent["sha256"] = sha256(p)[0]
            res["install_dir_inventory"].append(ent)

    res["install_log"] = log_facts(INSTALL_LOG) if os.path.exists(INSTALL_LOG) else {"exists": False}

    with open(os.path.join(SCRIPTS, "env_probe.json"), "w", encoding="utf-8") as f:
        json.dump(res, f, ensure_ascii=False, indent=1)
    print(json.dumps({k: (v if k != "install_log" else {"line_count": v.get("line_count"),
                                                        "key_hit_count": v.get("key_hit_count"),
                                                        "encoding": v.get("encoding")})
                      for k, v in res.items()}, ensure_ascii=False, indent=1)[:4000])


if __name__ == "__main__":
    main()
