"""Read-only SQLite probe for any file: python probe_sqlite.py <path>"""
import json
import sys

import fscheck

print(json.dumps(fscheck.sqlite_probe(sys.argv[1]), ensure_ascii=False, indent=1))
