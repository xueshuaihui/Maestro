from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
checked=0
for p in ROOT.rglob('*'):
    if not p.is_file() or '.git' in p.parts: continue
    try: data=p.read_bytes(); text=data.decode('utf-8')
    except UnicodeDecodeError as e: raise AssertionError(f'not UTF-8: {p}: {e}')
    if '\ufffd' in text: raise AssertionError(f'replacement character in {p}')
    checked+=1
print(f'PASS UTF-8 strict decode: {checked} files')
