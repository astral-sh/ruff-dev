"""Run with baseline and candidate built as described in README."""
import hashlib,subprocess,os
root='/workspace/extra/django'
L='django/db/models/lookups.py'
R='django/db/models/fields/related_lookups.py'
Q='django/db/models/sql/query.py'
for prefix in ([],[L,R,Q],[L],[Q]):
    results=[]
    for variant in ('base','focus'):
        proc=subprocess.run(
            ['/tmp/'+variant,'check','--python','.venv',*prefix,'django'],
            cwd=root,env=dict(os.environ,TY_MAX_PARALLELISM='1',RAYON_NUM_THREADS='1'),
            stdout=subprocess.PIPE,stderr=subprocess.STDOUT
        )
        results.append((proc.returncode,hashlib.sha256(proc.stdout).hexdigest()))
    print(prefix,results,flush=True)
    assert results[0]==results[1]
