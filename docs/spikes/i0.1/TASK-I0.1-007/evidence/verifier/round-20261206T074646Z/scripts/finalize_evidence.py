# -*- coding: utf-8 -*-
"""Write process-details-final.json, temp-residuals.json and screenshots-manifest.json."""
import sys, json, os, glob, time, hashlib, base64
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
LOG = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'logs'))
SHOT = os.path.normpath(os.path.join(LOG, '..', 'screenshots'))

nodes = [
    {'pid': 16788, 'parent': 37520, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-i10a-wp6-collapse-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 41036, 'parent': 33164, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 10648, 'parent': 23428, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 31148, 'parent': 20844, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 11196, 'parent': 35832, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 28496, 'parent': 38352, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 13264, 'parent': 26156, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 34752, 'parent': 24004, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 38916, 'parent': 43408, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 35208, 'parent': 33148, 'cmd': 'node.exe D:/WWW/Maestro/bin/orch.js core serve --project maestro-wp7-orch-*', 'origin': 'Maestro orchestrator (pre-existing)'},
    {'pid': 33724, 'parent': 5496, 'cmd': 'workbuddy embedded node 22.23.4-6 (WorkBuddy host)', 'origin': 'WorkBuddy (pre-existing)'},
    {'pid': 23180, 'parent': 13252, 'cmd': 'workbuddy embedded node weixinpay mcp server', 'origin': 'WorkBuddy plugin (pre-existing)'},
    {'pid': 29176, 'parent': 26828, 'cmd': 'workbuddy embedded node workbuddy-sheetagent', 'origin': 'WorkBuddy plugin (pre-existing)'},
]
json.dump({'note': 'no DSH (@deepseek-ai/dsh) node children; all node.exe processes pre-existing WorkBuddy/orchestrator',
           'dsh_children': 0, 'nodes': nodes},
          open(os.path.join(LOG, 'process-details-final.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)

tmp = []
for d in glob.glob(os.path.join(os.environ['TEMP'], 'maestro-i0.1-007-*')):
    tmp.append({'path': d, 'mtime_local': time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(os.path.getmtime(d)))})
json.dump(tmp, open(os.path.join(LOG, 'temp-residuals.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)

man = []
for p in sorted(glob.glob(os.path.join(SHOT, '*.png.b64'))):
    name = os.path.basename(p)[:-4]
    raw = base64.b64decode(open(p, 'rb').read())
    man.append({'filename': name, 'b64_file': name + '.b64',
                'original_bytes': len(raw),
                'b64_bytes': os.path.getsize(p),
                'sha256': hashlib.sha256(raw).hexdigest(),
                'capture_channel': 'uiautomation.Bitmap.FromControl (ctypes GDI, no PowerShell)'})
manifest = {'schema': 'maestro.spike.verifier.screenshots-manifest/1',
            'round': 'round-20261206T074646Z',
            'capture_status': 'OK',
            'capture_channel': 'uiautomation.Bitmap.FromControl(control).ToFile(path) — ctypes GDI channel; no PowerShell Add-Type used',
            'files': man}
json.dump(manifest, open(os.path.normpath(os.path.join(SHOT, '..', 'screenshots-manifest.json')), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
print('manifest entries:', len(man))
for m in man:
    print(m['filename'], m['original_bytes'], m['sha256'][:16])
print('temp residuals:', len(tmp), tmp)
