import os,sys,subprocess as sp,json,re,hashlib,time,tempfile,random
from pathlib import Path as P
root=P.cwd()
snap=json.load(open("ty-await/fastapi.json"))
assert snap["packages"]==open("freeze").read().splitlines()
os.chdir('proj/fastapi')
assert sp.check_output(['git','rev-parse','HEAD']).decode().strip()==snap['git']
assert sp.check_output(['.venv/bin/python','-VV']).decode().strip()==snap['python']
batch=int(sys.argv[1])
rng=random.Random(batch)
cpus=set(range(5))
names=['base','cand']
def digest(x):return hashlib.sha256(x).hexdigest()
for t in ([4,1] if batch==1 else [1,4]):
 env=dict(os.environ,TY_MAX_PARALLELISM=str(t),RAYON_NUM_THREADS=str(t))
 def run(name):
  with tempfile.TemporaryFile() as f,tempfile.TemporaryFile() as g:
   start=time.monotonic_ns()
   p=sp.Popen([root/name,*snap['cmd']],env=env,stdout=f,stderr=g)
   _,s,r=os.wait4(p.pid,0)
   wall=(time.monotonic_ns()-start)/1e6
   p.returncode=os.waitstatus_to_exitcode(s)
   f.seek(0);g.seek(0)
   o=f.read();e=g.read()
   verify=(p.returncode,digest(o),digest(e))
   if expected and verify!=expected:
    (root/'bad').write_bytes(o+e)
    raise ValueError((expected,verify))
   return verify,[wall,r.ru_maxrss,(r.ru_utime+r.ru_stime)*1000,r.ru_nvcsw,r.ru_nivcsw]
 expected=None
 for name in names:
  p=sp.run([root/name,*snap['cmd']],env=dict(env,TY_LOG='ty_python_semantic::types=debug'),capture_output=True)
  files=sorted(re.findall(rb"Checking file '([^\n]+)'",p.stderr))
  assert files and p.returncode in (0,1)
  verify=(p.returncode,digest(p.stdout),digest(b''))
  if expected:assert verify==expected and checked==files
  expected=verify;checked=files
  (root/'diagnostics').write_bytes(p.stdout)
  (root/'paths').write_bytes(b'\n'.join(files))
  print(json.dumps(dict(t=t,name=name,verify=verify,paths=digest(b'\n'.join(files)))),flush=True)
 for block in range(-1,32 if t==4 else 6):
  for k in rng.sample(range(5),5):
   os.sched_setaffinity(0,cpus-{k} if t==4 else {k})
   for i in range(2):
    order=names if (batch+i)%2 else names[::-1]
    row={n:run(n)[1] for n in order}
    print(json.dumps(dict(t=t,k=k,block=block,i=i,**row)),flush=True)
 os.sched_setaffinity(0,cpus)
