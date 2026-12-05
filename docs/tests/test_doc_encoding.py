from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
# Build-output directories are not authored text assets; scanning them makes the
# guard fail on any dev tree with node_modules/target present (ledger finding F-07).
# Everything outside these directories must still decode strictly as UTF-8.
EXCLUDED_DIRS={'.git','node_modules','target','dist','build','__pycache__','.venv','venv','.pytest_cache','.mypy_cache','.ruff_cache'}
checked=0
for p in ROOT.rglob('*'):
    if not p.is_file() or EXCLUDED_DIRS.intersection(p.parts): continue
    try: data=p.read_bytes(); text=data.decode('utf-8')
    except UnicodeDecodeError as e: raise AssertionError(f'not UTF-8: {p}: {e}')
    if '\ufffd' in text: raise AssertionError(f'replacement character in {p}')
    checked+=1
print(f'PASS UTF-8 strict decode: {checked} files (excluded dirs: {", ".join(sorted(EXCLUDED_DIRS))})')
