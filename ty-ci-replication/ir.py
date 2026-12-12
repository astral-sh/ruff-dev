import subprocess as s,os,json,sys,hashlib
from pathlib import Path
cand=sys.argv[1]
tag=cand=='c4'
if not tag and len(sys.argv)>3:
 import concurrent.futures
 def collect(name):
  s.run([sys.executable,'ir.py',cand,name],check=True,env={**os.environ,'OUTNAME':name})
 with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:list(pool.map(collect,sys.argv[2:]))
 sys.exit(0)
for p in map(json.loads,open('tagfreeze' if tag else 'freeze')):
 n=p['name']
 if n not in sys.argv[2:]:continue
 ref=next(x['warm'][0][2:4] for x in map(json.loads,open(cand+'.1')) if x['project']==n and x['threads']==4)
 for b in ('base',cand,cand,'base'):
  code=s.run(['bash','/tmp/pop/vg','/tmp/pop/'+b,*p['cmd']],env={**os.environ,'TY_MAX_PARALLELISM':'4','RAYON_NUM_THREADS':'4'},cwd=('/workspace/tag/' if tag else '/workspace/proj/')+n,stdout=s.PIPE,stderr=s.STDOUT)
  actual=[code.returncode,hashlib.sha256(code.stdout).hexdigest()]
  assert actual==ref,(actual,ref)
  c=int(Path('/tmp/pop/cache'+os.environ.get('OUTNAME','')).read_text().rsplit('summary:',1)[1])
  print(n,b,c,*actual,flush=True)
