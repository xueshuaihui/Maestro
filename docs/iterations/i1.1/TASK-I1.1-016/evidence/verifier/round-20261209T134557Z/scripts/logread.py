"""Print the client stdout log from an offset: `python logread.py [offset] [grep]`."""
import json
import sys

import vlib

offset = int(sys.argv[1]) if len(sys.argv) > 1 and sys.argv[1] != "-" else vlib.log_offset()
needle = sys.argv[2] if len(sys.argv) > 2 else None
lines = vlib.log_since(offset)
if needle:
    lines = [ln for ln in lines if needle in ln]
print(json.dumps({"offset_start": offset, "offset_end": vlib.log_offset(),
                  "count": len(lines), "lines": lines}, ensure_ascii=False, indent=1))
