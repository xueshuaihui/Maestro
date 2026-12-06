import json, re, os, hashlib
BASE=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOGS=os.path.join(BASE,'logs')
SPIKE=os.path.abspath(os.path.join(BASE,'..','..','..'))

def load_actual(n):
    d=json.load(open(os.path.join(LOGS,f'run-sc{n}.json'),encoding='utf-8'))
    m=re.search(r'exit=(\d+) \| bytes=(\d+) \| truncated=(\w+) \| stdout="(.*)"$',d['actual'])
    if not m: raise ValueError(f'cannot parse scenario {n}')
    obj=json.loads(json.loads('"'+m.group(4)+'"'))
    return d,obj,m

def ids(obj): return {a['id']:a for a in obj['assertions']}

results={}
d1,o1,m1=load_actual(1); a1=ids(o1)
req1=['worktree-a-added','worktree-b-added','parallel-paths-distinct','parallel-writes-committed','list-shows-both-worktrees','dirty-state-observed','dirty-worktree-remove-refused-by-git','removed-path-reusable','temp-workspace-cleaned']
results['CLIENT-TASK-I0.1-007-01']={'harness_outcome':d1['outcome'],'exit_code':int(m1.group(1)),'truncated':m1.group(3),'scenario':o1['scenario'],'ok':o1['ok'],'required_assertions':{k:a1[k]['passed'] for k in req1},'paths_distinct':a1['parallel-paths-distinct']['detail']['canonical_wt_a']!=a1['parallel-paths-distinct']['detail']['canonical_wt_b'],'all_required_pass':all(a1[k]['passed'] for k in req1)}

d2,o2,m2=load_actual(2); a2=ids(o2)
guard_ids=['R1-dotdot-traversal','R3-unc-path','R4-cross-volume','R6-dotgit-internal','R7-outside-root','R5-existing-non-empty-dir','R2-symlink-escape','R9-out-of-bounds-remove-refused-by-guard']
results['CLIENT-TASK-I0.1-007-02']={'harness_outcome':d2['outcome'],'exit_code':int(m2.group(1)),'truncated':m2.group(3),'scenario':o2['scenario'],'ok':o2['ok'],'guard':{k:{'passed':a2[k]['passed'],'rejected_by':a2[k]['detail'].get('rejected_by') or a2[k]['detail'].get('result',{}).get('rejected_by'),'error_code':a2[k]['detail'].get('error_code') or a2[k]['detail'].get('result',{}).get('error_code'),'git_invoked':a2[k]['detail'].get('git_invoked')} for k in guard_ids},'G2':a2['G2-same-branch-second-checkout-refused-by-git'],'G3':a2['G3-duplicate-branch-name-refused-by-git'],'all_required_pass':all(a2[k]['passed'] for k in guard_ids+['G1-first-checkout-succeeds','G2-same-branch-second-checkout-refused-by-git','G3-duplicate-branch-name-refused-by-git','temp-workspace-cleaned'])}

d3,o3,m3=load_actual(3); a3=ids(o3)
fixture=json.load(open(os.path.join(SPIKE,'fixtures','host-enforcement-matrix.json'),encoding='utf-8'))
fmap={x['capability_key']:x for x in fixture['classification_matrix']}
checks=[]
for e in o3['matrix']:
    f=fmap.get(e['k'])
    checks.append({'k':e['k'],'v':e['v'],'e':e['e'],'fixture_match':bool(f and f['observed']==e['v'] and f['enforcement']==e['e']),'fixture_evidence_source':f.get('evidence_source') if f else None})
results['CLIENT-TASK-I0.1-007-03']={'harness_outcome':d3['outcome'],'exit_code':int(m3.group(1)),'truncated':m3.group(3),'scenario':o3['scenario'],'ok':o3['ok'],'handshake':a3['handshake-ok-with-cwd'],'capabilities_match':a3['agent-capabilities-match-frozen-declared'],'cwd_process_level':a3['cwd-accepted-at-process-level'],'matrix_count':len(o3['matrix']),'measured_entries':o3['measured_entries'],'unknown_entries':o3['unknown_entries'],'matrix_fixture_comparison':checks,'all_fixture_match':all(x['fixture_match'] for x in checks),'unknown_sources_ok':all(x['fixture_evidence_source']=='not_measured_no_authenticated_session' for x in checks if x['v']=='unknown'),'true_keys':[x['k'] for x in checks if x['v']=='true'],'timed_out':a3['handshake-ok-with-cwd']['detail']['timed_out']}

for n in (1,2,3):
    d,o,m=load_actual(n)
    results[f'source-sc{n}']={'run_json_sha256':hashlib.sha256(open(os.path.join(LOGS,f'run-sc{n}.json'),'rb').read()).hexdigest(),'actual_sha256':hashlib.sha256(d['actual'].encode('utf-8')).hexdigest(),'recorded_at_utc':d['recorded_at_utc'],'duration_ms':d['duration_ms'],'adapter':d['adapter'],'build':d['build'],'daemon':d['daemon']}
open(os.path.join(LOGS,'validation.json'),'w',encoding='utf-8').write(json.dumps(results,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(results,ensure_ascii=False,indent=2))
