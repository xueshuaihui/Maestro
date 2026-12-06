# -*- coding: utf-8 -*-
"""Decode .png.b64 files back to .png for review; verify byte count and sha256
against screenshots-manifest.json. Usage: python decode_screenshots.py [outdir]"""
import base64, hashlib, json, os, sys

sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTDIR = os.path.normpath(os.path.join(HERE, '..', 'screenshots'))
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else SHOTDIR
manifest = json.load(open(os.path.join(SHOTDIR, 'screenshots-manifest.json'), encoding='utf-8'))
ok_all = True
for entry in manifest:
    name = entry['filename']
    b64 = os.path.join(SHOTDIR, name + '.b64')
    raw = base64.b64decode(open(b64, 'rb').read())
    sha = hashlib.sha256(raw).hexdigest()
    match_bytes = len(raw) == entry['original_bytes']
    match_sha = sha == entry['sha256']
    ok_all = ok_all and match_bytes and match_sha
    dst = os.path.join(OUT, name)
    if OUT != SHOTDIR:
        os.makedirs(OUT, exist_ok=True)
        open(dst, 'wb').write(raw)
    print(f'{name}: bytes {len(raw)}/{entry["original_bytes"]} {"OK" if match_bytes else "MISMATCH"} | sha256 {sha[:16]}... {"OK" if match_sha else "MISMATCH"}')
print('ALL OK' if ok_all else 'VERIFICATION FAILED')
