import subprocess as sp,hashlib,json,os,sys
from collections import Counter
cwd='/workspace/extra/django'
cmd=next(r['cmd'] for r in map(json.loads,open('/tmp/freeze')) if r['name']=='django')
expected=set()
for v in ['base','focus']:
 expected.add(hashlib.sha256(open('/tmp/django.'+v+'.4','rb').read()).hexdigest())
for t in [4,1]:
 seen={'base':Counter(),'focus':Counter()}
 for i in range(32 if t==4 else 3):
  for v in ['base','focus'][::1 if i%2==0 else -1]:
   r=sp.run(['/tmp/'+v,*cmd],cwd=cwd,env=dict(os.environ,RAYON_NUM_THREADS=str(t),TY_MAX_PARALLELISM=str(t)),stdout=sp.PIPE,stderr=sp.STDOUT)
   h=hashlib.sha256(r.stdout).hexdigest()
   seen[v][h]+=1
   print(t,i,v,r.returncode,h,flush=True)
   if h not in expected:
    open('/tmp/django-extra-'+h,'wb').write(r.stdout)
  if t==4 and i>=5 and set(seen['base'])==set(seen['focus']) and expected<=set(seen['base']):break
