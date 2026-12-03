import tempfile, subprocess, pathlib

def run(*args, cwd=None, check=True):
    return subprocess.run(['git',*args],cwd=cwd,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=check)
with tempfile.TemporaryDirectory() as td:
    root=pathlib.Path(td); bare=root/'remote.git'; a=root/'a'; b=root/'b'
    run('init','--bare',str(bare)); run('clone',str(bare),str(a));
    run('config','user.email','a@example.invalid',cwd=a);run('config','user.name','Worker A',cwd=a)
    (a/'seed').write_text('seed');run('add','seed',cwd=a);run('commit','-m','seed',cwd=a);run('branch','-M','main',cwd=a);run('push','-u','origin','main',cwd=a)
    run('symbolic-ref','HEAD','refs/heads/main',cwd=bare)
    run('clone',str(bare),str(b));run('config','user.email','b@example.invalid',cwd=b);run('config','user.name','Worker B',cwd=b)
    run('fetch','origin',cwd=a);run('fetch','origin',cwd=b)
    # Both clients branch from same control tip and create competing child commits.
    for repo,who in [(a,'A'),(b,'B')]:
        run('checkout','-B','control-work','origin/main',cwd=repo)
        (repo/f'claim-{who}').write_text(who);run('add',f'claim-{who}',cwd=repo);run('commit','-m',f'claim {who}',cwd=repo)
    first=run('push','origin','HEAD:refs/heads/maestro-control',cwd=a,check=False)
    assert first.returncode==0, first.stderr
    second=run('push','origin','HEAD:refs/heads/maestro-control',cwd=b,check=False)
    assert second.returncode!=0, 'second concurrent non-FF update unexpectedly accepted'
    run('fetch','origin','refs/heads/maestro-control:refs/remotes/origin/maestro-control',cwd=b)
    print('PASS local bare-remote fast-forward CAS: exactly one competing update accepted')
