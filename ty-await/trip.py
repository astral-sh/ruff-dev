import os,sys,json,re,time,subprocess as sp,tempfile,hashlib,statistics as st,pathlib
t,rounds=map(int,sys.argv[1:])
name="fastapi"
p=next(p for p in map(json.loads,open("/tmp/freeze"))if p["name"]==name)
os.chdir('/workspace/proj/'+name)
env={**os.environ,"TY_MAX_PARALLELISM":str(t),"RAYON_NUM_THREADS":str(t)}
def run(bin):
 with tempfile.TemporaryFile() as f:
  cmd=["/tmp/f"+bin,*p['cmd']]
  start=time.perf_counter_ns()
  child=sp.Popen(cmd,env=env,stdout=f,stderr=sp.STDOUT)
  _,s,r=os.wait4(child.pid,0)
  elapsed=time.perf_counter_ns()-start
  child.returncode=os.waitstatus_to_exitcode(s)
  f.seek(0)
  h=hashlib.file_digest(f,'sha256').hexdigest()
 return [elapsed/1e6,r.ru_maxrss,child.returncode,h,1000*(r.ru_utime+r.ru_stime),r.ru_nvcsw,r.ru_nivcsw]
for i in range(-1,rounds):
 order=(("base","async","g"),("g","async","base"),("base","g","async"),("async","g","base"))[i%4]
 print(json.dumps({k:run(k)for k in order}),flush=True)
