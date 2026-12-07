"""Write screenshots/screenshots-manifest.json for the captured PNGs."""

import hashlib
import io
import json
import os

from uia_common import SHOT_DIR

manifest = []
for name in sorted(os.listdir(SHOT_DIR)):
    if not name.lower().endswith(".png"):
        continue
    path = os.path.join(SHOT_DIR, name)
    data = open(path, "rb").read()
    manifest.append(
        {
            "filename": name,
            "bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
            "channel": "uiautomation.Bitmap.FromControl(control).ToFile(path) [GDI]",
            "source": "real installed Maestro Desktop Client window on the interactive desktop",
        }
    )

out = os.path.join(SHOT_DIR, "screenshots-manifest.json")
with io.open(out, "w", encoding="utf-8") as handle:
    json.dump({"count": len(manifest), "screenshots": manifest}, handle, ensure_ascii=False, indent=2)
print("count=%d -> %s" % (len(manifest), out))
