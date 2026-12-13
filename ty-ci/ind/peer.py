import os,sys,json,re,time,subprocess as sp,tempfile,hashlib,statistics as st
env={**os.environ,"TY_MAX_PARALLELISM":"4","RAYON_NUM_THREADS":"4"}
bins=["/tmp/vldref","/tmp/vldpeer"]
cmd=["check","--python",".venv","numpy"]
def run(b):
 with tempfile.TemporaryFile() as f:
  start=time.perf_counter_ns()
  child=sp.Popen([b,*cmd],env=env,stdout=f,stderr=sp.STDOUT)
  _,s,r=os.wait4(child.pid,0)
  elapsed=time.perf_counter_ns()-start
  child.returncode=os.waitstatus_to_exitcode(s)
  f.seek(0)
  h=hashlib.file_digest(f,'sha256').hexdigest()
 return [elapsed/1e6,r.ru_maxrss,child.returncode,h,1000*(r.ru_utime+r.ru_stime),r.ru_nvcsw,r.ru_nivcsw]
warm=[run(b) for b in bins]
rows=[]
for i in range(10):
 direction=1 if i%2==0 else -1
 rows.append([run(b) for b in bins[::direction]][::direction])
 print(json.dumps(rows[-1]),file=sys.stderr,flush=True)
ratios=[b[0]/a[0] for a,b in rows]
mem=[st.median(r[k][1] for r in rows) for k in (0,1)]
print(json.dumps(dict(project="numpy",threads=4,reduction=100*(1-st.median(ratios)),rss=mem,delta_kib=mem[1]-mem[0],rss_pct=100*(mem[1]/mem[0]-1),mad_pct=100*st.median(abs(x-st.median(ratios)) for x in ratios),same=all(a[2:4]==warm[0][2:4] for pair in [warm,*rows] for a in pair),warm=warm,rows=rows)),flush=True)
