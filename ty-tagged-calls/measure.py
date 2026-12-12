import json,sys,subprocess as sp,os,time,re,hashlib
from pathlib import Path as P
phase=sys.argv[1]
def run(n,t,x,k):
 os.sched_setaffinity(0,({3} if t==1 else range(1,5)))
 root='/tmp/'+n
 e=dict(os.environ,TY_MAX_PARALLELISM=str(t),RAYON_NUM_THREADS=str(t),VALGRIND_LIB='/tmp/vg/usr/libexec/valgrind')
 cmd=['/tmp/'+x,'check','--python','.venv',*json.load(open('projects.json'))[n]['check_paths']]
 if k=='files':cmd+=['-vv']
 if k=='ir':cmd=['/tmp/vg/usr/bin/valgrind','--tool=cachegrind','--cachegrind-out-file=/tmp/fir','--log-file=/tmp/fil',*cmd]
 with open('/tmp/fout','wb') as f,open('/tmp/ferr','wb') as g:
  start=time.perf_counter_ns()
  proc=sp.Popen(cmd,cwd=root,stdout=f,stderr=g,env=e)
  _,status,r=os.wait4(proc.pid,0)
  dur=time.perf_counter_ns()-start
  proc.returncode=os.waitstatus_to_exitcode(status)
 data=P('/tmp/fout').read_bytes()+b'\x00'+P('/tmp/ferr').read_bytes()
 if k=='files':
  files=sorted(set(re.findall(rb"DEBUG Checking file '([^']+)'",data)))
  assert files
  data=b'\n'.join(files)
 basename=n+('.files' if k=='files' else '.diag')
 data=str(proc.returncode).encode()+b'\n'+data
 if not P(basename).exists():P(basename).write_bytes(data)
 if P(basename).read_bytes()!=data:
  P(basename+'.'+x.replace('/','-')+str(t)+'.DIFF').write_bytes(data)
  raise RuntimeError(basename)
 if k=='ir':
  log=P('/tmp/fir').read_text()
  assert 'events: Ir\n' in log
  return int(log.split('summary:')[-1].strip())
 return [dur,r.ru_maxrss,r.ru_utime+r.ru_stime]
for batch in range(2 if phase in ('wall','ir') else 1):
 for n in sys.argv[2:][::1-2*batch]:
  for t in ((int(os.getenv('COUNT_THREADS','1')),) if phase=='ir' else (1,4)[::1-2*batch]):
   k=phase
   if k=='wall':head=P('/proc/stat').read_text().splitlines()[:6]
   for j in (range(-2,int(os.getenv('PAIRS','16'))) if phase=='wall' else range(4 if phase=='native' else 1)):
    out={x:run(n,t,x,k) for x in (['safe/ty','base'] if (j+batch)%2 else ['base','safe/ty'])}
    print(json.dumps([n,t,batch,j,out]),flush=True)
   if k=='wall':
    with open(sys.argv[0]+'.cpu','a') as fp:print(json.dumps([n,t,batch,head,P('/proc/stat').read_text().splitlines()[:6]]),file=fp)
