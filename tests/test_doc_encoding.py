from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
# Build-output directories are not authored text assets; scanning them makes the
# guard fail on any dev tree with node_modules/target present (ledger finding F-07).
# Non-authored binary payloads (client-verification screenshots, app icons) are
# additionally skipped *by suffix* (EXCLUDED_SUFFIXES, counted and printed below);
# every other file, including all authored documents, must still decode strictly
# as UTF-8.
EXCLUDED_DIRS={'.git','node_modules','target','dist','build','__pycache__','.venv','venv','.pytest_cache','.mypy_cache','.ruff_cache','.workbuddy',
               # Per-round client gate output (scripts/client_harness.py): compiled
               # axctl driver, screenshots, logs — machine-local, gitignored.
               'evidence'}
# Only suffixes this repository actually ships as binary payloads (4 tracked PNGs
# under evidence/runs/**/screens/ plus spike icon assets, and the SQLite
# snapshot/WAL payloads preserved by a real-client-verification round). `.pdf`/
# `.zip` were dropped: the repo tracks none of them, so pre-authorising them would
# silently exempt any future authored PDF/zip from the decode check.
EXCLUDED_SUFFIXES={'.png','.jpg','.jpeg','.gif','.webp','.icns','.ico','.mp4','.mov','.webm',
                   '.db','.db-wal','.db-shm'}
# Finder metadata is binary, has no suffix and is never an authored asset.
EXCLUDED_NAMES={'.DS_Store'}
checked=0
skipped_binary=0
for p in ROOT.rglob('*'):
    if not p.is_file() or p.name in EXCLUDED_NAMES or EXCLUDED_DIRS.intersection(p.parts): continue
    if p.suffix.lower() in EXCLUDED_SUFFIXES:
        skipped_binary+=1
        continue
    try: data=p.read_bytes(); text=data.decode('utf-8')
    except UnicodeDecodeError as e: raise AssertionError(f'not UTF-8: {p}: {e}')
    if '\ufffd' in text: raise AssertionError(f'replacement character in {p}')
    checked+=1
print(f'PASS UTF-8 strict decode: {checked} files (excluded dirs: {", ".join(sorted(EXCLUDED_DIRS))}; '
      f'skipped {skipped_binary} binary payload(s) by suffix)')
