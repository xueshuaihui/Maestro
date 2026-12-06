from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
# Build-output directories are not authored text assets; scanning them makes the
# guard fail on any dev tree with node_modules/target present (ledger finding F-07).
# Everything outside these directories must still decode strictly as UTF-8.
EXCLUDED_DIRS={'.git','node_modules','target','dist','build','__pycache__','.venv','venv','.pytest_cache','.mypy_cache','.ruff_cache'}
# Binary evidence payloads are not authored documents: client-verification
# screenshots live under evidence/runs/**/screens/ and must never be decoded as
# text. They are excluded from FILE_INDEX/SHA256SUMS for the same reason, so the
# two guards stay consistent about what counts as a "doc".
EXCLUDED_SUFFIXES={'.png','.jpg','.jpeg','.gif','.webp','.icns','.ico','.pdf','.zip','.mp4','.mov','.webm'}
checked=0
skipped_binary=0
for p in ROOT.rglob('*'):
    if not p.is_file() or EXCLUDED_DIRS.intersection(p.parts): continue
    if p.suffix.lower() in EXCLUDED_SUFFIXES:
        skipped_binary+=1
        continue
    try: data=p.read_bytes(); text=data.decode('utf-8')
    except UnicodeDecodeError as e: raise AssertionError(f'not UTF-8: {p}: {e}')
    if '\ufffd' in text: raise AssertionError(f'replacement character in {p}')
    checked+=1
print(f'PASS UTF-8 strict decode: {checked} files (excluded dirs: {", ".join(sorted(EXCLUDED_DIRS))}; '
      f'skipped {skipped_binary} binary payload(s) by suffix)')
