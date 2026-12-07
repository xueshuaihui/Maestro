"""Read the WebView document URL (ValuePattern) and visible page headings."""
import json

import uiautomation as auto

win = auto.WindowControl(searchDepth=1, Name="Maestro Desktop Client")
out = {}
try:
    doc = win.DocumentControl()
    vp = doc.GetValuePattern()
    out["document_url"] = vp.Value
except Exception as exc:  # noqa: BLE001
    out["document_url_error"] = str(exc)
try:
    out["document_name"] = doc.Name
except Exception as exc:  # noqa: BLE001
    out["document_name_error"] = str(exc)
print(json.dumps(out, ensure_ascii=False))
