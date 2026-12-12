import os,json,subprocess as sp,tempfile,re,statistics as st,time,sys,hashlib,random
from pathlib import Path
root=Path('/workspace')
candidate,m1,m4,*names=sys.argv[1:]
cases={p['name']:p for p in map(json.loads,open('/tmp/freeze'))}
def sha(data):return hashlib.sha256(data).hexdigest()
import shutil
locations={}
def place(block):
 arms=['base',candidate][::1 if (batch+block)%2 else -1]
 for i,b in enumerate(arms):
  f=root/('replica'+str(i))
  shutil.copyfile(root/('basefat' if b=='base' else b),f)
  f.chmod(0o700)
  locations[b]=f
def run(b,debug=False):
 link=root/'ty'
 link.unlink(missing_ok=True)
 os.link(locations[b],link)
 env=dict(os.environ,TY_MAX_PARALLELISM=str(t),RAYON_NUM_THREADS=str(t))
 if debug:env['TY_LOG']='ty_python_semantic::types=debug'
 command=[str(link),*p['cmd']]
 with tempfile.TemporaryFile() as out,tempfile.TemporaryFile() as err:
  start=time.perf_counter_ns()
  proc=sp.Popen(command,env=env,cwd=d,stdout=out,stderr=err)
  _,rc,u=os.wait4(proc.pid,0)
  end=time.perf_counter_ns()
  proc.returncode=os.waitstatus_to_exitcode(rc)
  out.seek(0); err.seek(0)
  stdout,stderr=out.read(),err.read()
 if debug:
  paths=sorted(re.findall(rb"Checking file '([^\n]+)'",stderr))
  assert paths and len(set(paths))==len(paths)
  return [proc.returncode,len(paths),sha(b'\0'.join(paths))]
 sig=[proc.returncode,sha(stdout),sha(stderr)]
 if sig != ref:
  (root/'outputs'/sha(stdout)).write_bytes(stdout)
  (root/'outputs'/sha(stderr)).write_bytes(stderr)
  assert ref is None or ref==sig,(ref,sig,n,t,b)
 return [end-start,u.ru_maxrss,u.ru_nvcsw,u.ru_nivcsw,u.ru_stime+u.ru_utime],sig
def state():return [time.time(),open('/proc/stat').readline(),open('/sys/fs/cgroup/cpu.stat').read()]
(root/'outputs').mkdir(exist_ok=True)
for batch in [1,2]:
 for n in names[::3-2*batch]:
  p=cases[n]; d=root/'proj'/n
  assert sp.check_output(['git','rev-parse','HEAD'],cwd=d,text=True).strip()==p['git']
  assert sorted(sp.check_output(['uv','pip','freeze','--python','.venv'],cwd=d,text=True).splitlines())==sorted(p['packages'])
  for t,m in [(1,int(m1)),(4,int(m4))][::3-2*batch]:
   if not m: continue
   os.sched_setaffinity(0,{2} if t==1 else {1,2,3,4})
   bins=['base',candidate]
   place(0)
   a=run('base',True); c=run(candidate,True); assert a==c and a[0] in (0,1)
   ref=None
   for b in bins*3:_,ref=run(b)
   assert ref[0]==a[0]
   begin=state()
   pairs=[]
   for i in range(m):
    if i%16==0 and i>0:
     place(i//16)
     for b in bins+bins[::-1]:run(b)
    order=1 if (batch+i)%2 else -1
    pairs.append([run(b)[0] for b in bins[::order]][::order])
   print(json.dumps(dict(candidate=candidate,project=n,batch=batch,t=t,diagnostics=ref,files=a,start=begin,end=state(),pairs=pairs)),flush=True)
