import os,sys,json,re,time,subprocess as sp,tempfile,hashlib,statistics as st,pathlib,difflib
pkgs={p["github_url"].split("/")[-1]:p for p in json.load(open("/tmp/pop/manifest"))["packages"]}
mode,cand,*names=sys.argv[1:]
def sha(x):return hashlib.sha256(x).hexdigest()
for name in names:
 os.chdir('/workspace/proj/'+name)
 cmd=['check','--python','.venv',*pkgs[name].get("check_paths",[])]
 if mode=='freeze':
  print(json.dumps(dict(name=name,git=sp.check_output(['git','rev-parse','HEAD'],text=True).strip(),cmd=cmd,python=sp.check_output(['.venv/bin/python','-VV'],text=True).strip(),packages=sp.check_output(['uv','pip','freeze','--python','.venv'],text=True,env={**os.environ,'UV_CACHE_DIR':'/tmp/pop/uv'}).splitlines())),flush=True)
  continue
 for t in (1,4):
  env={**os.environ,"TY_MAX_PARALLELISM":str(t),"RAYON_NUM_THREADS":str(t)}
  bins=["/tmp/pop/base","/tmp/pop/"+cand]
  if mode=='verify':
   both=[]
   for b in bins:
    a=sp.run([b,*cmd],env={**env,"TY_LOG":"ty_python_semantic::types=debug"},capture_output=True)
    paths=sorted(re.findall(rb"Checking file '([^\n]+)'",a.stderr))
    both.append(dict(count=len(paths),files=sha(b'\0'.join(paths)),status=a.returncode,stdout=sha(a.stdout)))
    pathlib.Path('/tmp/pop/'+name+b[4:].replace('/','_')+str(t)+'.txt').write_bytes(a.stdout)
   print(json.dumps(dict(project=name,threads=t,validation=both,ok=bool(paths) and both[0]==both[1] and a.returncode in (0,1))),flush=True)
   continue
  def stats():
   cpu=[int(x) for x in open('/proc/stat').readline().split()[1:]]
   cg=dict(line.split() for line in open('/sys/fs/cgroup/cpu.stat'))
   return [sum(cpu[:8]),cpu[7],int(cg['throttled_usec'])]
  def run(b):
   with tempfile.TemporaryFile() as f:
    a=stats()
    start=time.perf_counter_ns()
    child=sp.Popen([b,*cmd],env=env,stdout=f,stderr=sp.STDOUT)
    _,s,r=os.wait4(child.pid,0)
    elapsed=time.perf_counter_ns()-start
    child.returncode=os.waitstatus_to_exitcode(s)
    delta=[y-x for x,y in zip(a,stats())]
    f.seek(0)
    h=hashlib.file_digest(f,'sha256').hexdigest()
   return [elapsed/1e6,r.ru_maxrss,child.returncode,h,1000*(r.ru_utime+r.ru_stime),r.ru_nvcsw,r.ru_nivcsw,*delta]
  warm=[run(b) for b in bins]
  rows=[];aa=[]
  for i in range(12 if t==1 else int(mode)):
   direction=1 if i%2==0 else -1
   rows.append([run(b) for b in bins[::direction]][::direction])
   if t==4 and i%4==3:
    aa.append([run(bins[0]),run(bins[0])])
    aa.append([run(bins[0]),run(bins[0])][::-1])
  ratios=[b[0]/a[0] for a,b in rows]
  mem=[st.median(r[k][1] for r in rows) for k in (0,1)]
  print(json.dumps(dict(project=name,threads=t,reduction=100*(1-st.median(ratios)),rss=mem,delta_kib=mem[1]-mem[0],rss_pct=100*(mem[1]/mem[0]-1),mad_pct=100*st.median(abs(x-st.median(ratios)) for x in ratios),same=all(a[2:4]==warm[0][2:4] for pair in [warm,*rows,*aa] for a in pair),warm=warm,rows=rows,aa=aa)),flush=True)
