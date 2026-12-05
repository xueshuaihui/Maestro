import tempfile, subprocess, pathlib

def run(*args, cwd=None, check=True):
    return subprocess.run(['git',*args],cwd=cwd,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=check)
with tempfile.TemporaryDirectory() as td:
    root=pathlib.Path(td); bare=root/'remote.git'; a=root/'a'; b=root/'b'
    run('init','--bare',str(bare)); run('clone',str(bare),str(a))
    run('config','user.email','a@example.invalid',cwd=a); run('config','user.name','Worker A',cwd=a)
    (a/'tasks').mkdir(); (a/'tasks/tasks.yaml').write_text('tasks:\n- task_id: TASK-1\n  status: ready\n',encoding='utf-8')
    run('add','tasks/tasks.yaml',cwd=a); run('commit','-m','seed main task registry',cwd=a); run('branch','-M','main',cwd=a); run('push','-u','origin','main',cwd=a)
    run('symbolic-ref','HEAD','refs/heads/main',cwd=bare)
    run('clone',str(bare),str(b)); run('config','user.email','b@example.invalid',cwd=b); run('config','user.name','Worker B',cwd=b)
    run('fetch','origin','main',cwd=a); run('fetch','origin','main',cwd=b)
    # Both workers create competing main state updates from exactly the same main commit.
    for repo,claim in [(a,'machine-a-claim'),(b,'machine-b-claim')]:
        run('checkout','-B','main','origin/main',cwd=repo)
        (repo/'tasks/tasks.yaml').write_text(f'tasks:\n- task_id: TASK-1\n  status: claimed\n  claim_id: {claim}\n',encoding='utf-8')
        run('add','tasks/tasks.yaml',cwd=repo); run('commit','-m',f'claim from {claim}',cwd=repo)
    first=run('push','origin','HEAD:refs/heads/main',cwd=a,check=False)
    second=run('push','origin','HEAD:refs/heads/main',cwd=b,check=False)
    assert first.returncode==0, first.stderr
    assert second.returncode!=0, 'second concurrent non-FF main update unexpectedly accepted'
    run('fetch','origin','main',cwd=b)
    remote=run('show','origin/main:tasks/tasks.yaml',cwd=b).stdout
    assert 'machine-a-claim' in remote and 'machine-b-claim' not in remote
    # A losing claimant may only retry after reading the current main state and selecting a different ready task.
    print('PASS local bare-remote main fast-forward CAS: exactly one competing claim update accepted')
