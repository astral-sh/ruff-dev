import hashlib, json, os, sys, subprocess as sp
from pathlib import Path
root=Path("/workspace")
candidate,project=sys.argv[1:]
ref=next(r['diagnostics'] for r in map(json.loads,open(os.environ.get('REF',candidate)+'.jsonl')) if r['project']==project and r['t']==4)
cmd=next(p['cmd'] for p in map(json.loads,open('/tmp/freeze')) if p['name']==project)
env=dict(os.environ,TY_MAX_PARALLELISM='4',RAYON_NUM_THREADS='4',VALGRIND_LIB='/tmp/vg/usr/libexec/valgrind')
for b in ['basefat',candidate,candidate,'basefat']:
 result=sp.run(['/tmp/vg/usr/bin/valgrind','--tool=cachegrind','--cache-sim=no','--branch-sim=no',f'--log-file=/tmp/vg.{candidate}.{project}.log',f'--cachegrind-out-file=/tmp/vg.{candidate}.{project}.out',str(root/b),*cmd],cwd=root/'proj'/project,env=env,capture_output=True)
 assert [result.returncode,hashlib.sha256(result.stdout).hexdigest(),hashlib.sha256(result.stderr).hexdigest()]==ref,Path(f'/tmp/vg.{candidate}.{project}.log').read_text()
 ir=int(Path(f'/tmp/vg.{candidate}.{project}.out').read_text().split('summary:')[-1])
 print(project,candidate,b,ir,flush=True)
