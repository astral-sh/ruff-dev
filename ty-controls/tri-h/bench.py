from setup import *
import time,hashlib,statistics as st
W=pl.Path('/workspace')
def check(name,exe,threads,batch,i):
 d=W/'projects'/name
 path=d.parent/(name+'-'+exe)
 with path.open("wb") as out, open(str(path)+'.err','wb') as err:
  args=[str(W/('tri-base' if exe=='base' else exe)),'check','--python','.venv',*p[name].get('check_paths',['.'])]
  env={**os.environ,'TY_MAX_PARALLELISM':str(threads)}
  steal=int(open("/proc/stat").readline().split()[8])
  t=time.monotonic_ns()
  pr=sp.Popen(args,cwd=d,stdout=out,stderr=err,env=env)
  _,s,r=os.wait4(pr.pid,0)
  dt=time.monotonic_ns()-t
  steal=int(open("/proc/stat").readline().split()[8])-steal
  pr.returncode=os.waitstatus_to_exitcode(s)
 def digest(file):
  with open(file,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
 return dict(exe=exe,project=name,threads=threads,batch=batch,pair=i,ns=dt,steal_ticks=steal,cpu_s=r.ru_utime+r.ru_stime,nvcsw=r.ru_nvcsw,nivcsw=r.ru_nivcsw,KiB=r.ru_maxrss,status=pr.returncode,out=digest(path),err=digest(str(path)+'.err'))
def bench(name,exe,threads,batch,n):
 ratios=[]
 for i in range(-1,n):
  order=['base',exe]
  if (i+batch)%2:order.reverse()
  pair={b:check(name,b,threads,batch,i) for b in order}
  a,b=pair['base'],pair[exe]
  ok=a['status'] in (0,1) and all(a[k]==b[k] for k in ('out','err','status'))
  if not ok:
   print('DIFF',name,threads,batch,i,flush=True,file=sys.stderr)
   for binary in order:
    for suffix in ('','.err'):
     path=W/'projects'/(name+'-'+binary+suffix)
     dst=W/'projects'/(name+'-'+binary+suffix+'.diff.'+pair[binary]['err' if suffix else 'out'])
     if not dst.exists():path.rename(dst)
  print(json.dumps(pair),flush=True)
  if i>=0:ratios.append(b['ns']/a['ns'])
 if ratios:print(name,threads,batch,round(100*(1-st.median(ratios)),3),flush=True,file=sys.stderr)
if __name__=='__main__':
 for batch in range(int(sys.argv[2])):
  for name in sys.argv[4:]:
   for t in (1,4):bench(name,sys.argv[1],t,batch,min(12,int(sys.argv[3])) if t==1 else int(sys.argv[3]))
