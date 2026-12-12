import os,hashlib,subprocess,json,pathlib
case=next(r for r in map(json.loads,open('ty-await/default4')) if r["name"]=='django')
def check(t,paths):
 return subprocess.run(['/workspace/base','check','--python','.venv',*paths],cwd='/workspace/proj/django',env=dict(os.environ,TY_MAX_PARALLELISM=str(t)),capture_output=True)
for i in (1,-1):
 r=check(1,['django/db/models/sql/query.py','django/db/models/sql/where.py'][::i])
 for line in r.stdout.decode().splitlines():
  if 'select' in line and 'Divergent' in line:print(i,line,flush=True)
for i in range(24):
 r=check(4,['django'])
 h=hashlib.sha256(r.stdout+r.stderr).hexdigest()
 print(4,i,r.returncode,h,flush=True)
 if case['fasync']['output']==h:break
else:raise ValueError('Candidate output unseen on baseline')
