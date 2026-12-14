"""Archive the pre-run Maestro profile artefacts with paths + hashes.

Never deletes anything: hashes every artefact, copies the DB artefacts into
archive/profile-pre/, then MOVES only the DB artefacts out of the live profile
so the run starts from a freshly created database. EBWebView (WebView2 cache)
and any other user data stay untouched.
"""
import hashlib
import json
import os
import shutil
import time

PROFILE = r"C:\Users\xuesh\AppData\Local\local.maestro.desktop"
ROUND = r"C:\Users\xuesh\.maestro\worktrees\w-client-017\docs\iterations\i1.1\TASK-I1.1-017\evidence\verifier\round-20261212T043038Z"
ARCH = os.path.join(ROUND, "archive", "profile-pre")
os.makedirs(ARCH, exist_ok=True)


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def walk(rel):
    root = os.path.join(PROFILE, rel) if rel else PROFILE
    out = []
    if os.path.isfile(root):
        out.append({"path": root, "bytes": os.path.getsize(root), "sha256": sha(root)})
        return out
    for base, _dirs, files in os.walk(root):
        for f in sorted(files):
            p = os.path.join(base, f)
            try:
                out.append({"path": p, "bytes": os.path.getsize(p), "sha256": sha(p)})
            except OSError as exc:
                out.append({"path": p, "error": str(exc)})
    return out


DB_ARTEFACTS = ["maestro.db", "migrations", "backups", "diagnostics"]
manifest = {
    "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "profile_root": PROFILE,
    "note": "hashes of every pre-run DB artefact and of runtime/daemon.json; "
            "runtime/daemon.json is left in place (recorded only)",
    "artefacts": {},
    "runtime_publication": {},
}
for rel in DB_ARTEFACTS + ["runtime/daemon.json"]:
    p = os.path.join(PROFILE, rel)
    if not os.path.exists(p):
        manifest["artefacts"][rel] = {"exists": False}
        continue
    entries = walk(rel)
    manifest["artefacts"][rel] = {"exists": True, "entries": entries}
    if rel == "runtime/daemon.json":
        manifest["runtime_publication"] = {
            "exists": True,
            "path": p,
            "sha256": entries[0]["sha256"],
            "bytes": entries[0]["bytes"],
            "content": json.load(open(p, encoding="utf-8")),
        }

with open(os.path.join(ROUND, "archive", "profile-manifest.json"), "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=1)

# copy (not move) every DB artefact into the archive, preserving relative paths
for rel in DB_ARTEFACTS:
    src = os.path.join(PROFILE, rel)
    if not os.path.exists(src):
        continue
    dst = os.path.join(ARCH, rel)
    if os.path.isdir(src):
        shutil.copytree(src, dst, dirs_exist_ok=True)
    else:
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copy2(src, dst)

# move the live DB artefacts aside so the app recreates a fresh database
moved = []
for rel in DB_ARTEFACTS:
    src = os.path.join(PROFILE, rel)
    if not os.path.exists(src):
        continue
    dst = os.path.join(ARCH, "moved-from-live", rel)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.move(src, dst)
    moved.append({"from": src, "to": dst})

with open(os.path.join(ROUND, "archive", "profile-move-log.json"), "w", encoding="utf-8") as fh:
    json.dump({"at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "moved": moved}, fh, indent=1)

print(json.dumps({"db_artefacts": list(manifest["artefacts"]), "moved": len(moved),
                  "publication": manifest["runtime_publication"].get("sha256")}, indent=1))
