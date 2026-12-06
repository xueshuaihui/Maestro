#!/usr/bin/env python3
"""Decode repository-safe .png.b64 evidence and verify size/SHA-256."""
import base64, hashlib, json, os, sys
root=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
manifest_path=os.path.join(root,'screenshots-manifest.json')
manifest=json.load(open(manifest_path,encoding='utf-8'))
outdir=os.path.join(root,'screenshots','decoded')
os.makedirs(outdir,exist_ok=True)
results=[]
for item in manifest.get('files',[]):
    b64_path=os.path.join(root,'screenshots',item['b64_file'])
    raw=base64.b64decode(open(b64_path,'rb').read(),validate=True)
    sha=hashlib.sha256(raw).hexdigest()
    ok=len(raw)==item['original_bytes'] and sha==item['sha256']
    with open(os.path.join(outdir,item['filename']),'wb') as f: f.write(raw)
    results.append({'filename':item['filename'],'bytes':len(raw),'sha256':sha,'verified':ok})
report={'checked':len(results),'all_verified':all(x['verified'] for x in results),'results':results,'note':'No screenshots were captured in this round; see screenshots-manifest.json capture_status.'}
with open(os.path.join(root,'logs','decode-verification.json'),'w',encoding='utf-8') as f: json.dump(report,f,ensure_ascii=False,indent=2); f.write('\n')
print(json.dumps(report,ensure_ascii=False,indent=2))
sys.exit(0 if report['all_verified'] else 1)
