"""Native RSS only, with full diagnostic hashes on every replicate."""
import json,os,sys,statistics,tempfile,hashlib,subprocess
import fcntl
lock = open("/tmp/rix.lock","a")
fcntl.flock(lock,fcntl.LOCK_SH)
b=sys.argv[1];cases={p['name']:p for p in map(json.loads,open('freeze'))}
for t in [1,4]:
 for row in map(json.loads,open(f'{b}.audit{t}')):
  if row['pct'] < 1.5:continue
  name=row['name'];p=cases[name]; rows=[]
  config=dict(os.environ,TY_MAX_PARALLELISM=str(t),RAYON_NUM_THREADS=str(t))
  for n in range(11):
   x={}
   for which in row['order'][::1 if n%2 else -1]:
    with tempfile.TemporaryFile() as stdout,tempfile.TemporaryFile() as stderr:
     proc=subprocess.Popen(['/workspace/tfaudit/'+which,*p['cmd']],cwd='/workspace/proj/'+name,env=config,stdout=stdout,stderr=stderr)
     _,status,ru=os.wait4(proc.pid,0);proc.returncode=os.waitstatus_to_exitcode(status)
     stderr.seek(0);stdout.write(stderr.read());stdout.seek(0)
     h=hashlib.file_digest(stdout,'sha256').hexdigest()
     x[which]=[ru.ru_maxrss,proc.returncode,h]
   rows.append(x)
  a,c=(statistics.median(x[k][0] for x in rows[1:]) for k in ('sbase',b))
  ok=all(x[k][1:]==[row[k]['rc'],row[k]['output']] for x in rows for k in ('sbase',b))
  print(json.dumps(dict(name=name,threads=t,ok=ok,base_kib=a,patch_kib=c,delta_kib=c-a,pct=100*(c/a-1),rows=rows)),flush=True)
