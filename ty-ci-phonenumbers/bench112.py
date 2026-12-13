import csv,sys,os,time,tempfile,hashlib,subprocess,re,json
from pathlib import Path
root=Path(__file__).resolve().parent
out=csv.writer(sys.stdout)
out.writerow(['name','threads','batch','pair','binary','seconds','kib','exit','stdout_sha','stderr_sha','files','files_sha'])
batch,candidate,*names=sys.argv[1:]
audit=batch=='audit'
projects=[dict(name='phones',cmd=['check','--python','.venv','python/phonenumbers'])]
for p in projects:
 name=p['name']
 if names and name not in names: continue
 cwd=root/'proj'/name
 if not cwd.exists():continue
 for threads in map(int, os.getenv('THREADS','1 4').split()):
  env=dict(os.environ,TY_MAX_PARALLELISM=str(threads),RAYON_NUM_THREADS=str(threads))
  for pair in range(0 if audit else -1,1 if audit else int(os.environ.get('PAIRS',10))):
   for b in (['base',candidate] if pair%2==0 else [candidate,'base']):
    cmd=[str(root/(os.getenv("BASELINE","base") if b=="base" else b)),*p['cmd']]
    with tempfile.TemporaryFile() as so,tempfile.TemporaryFile() as se:
     start=time.perf_counter()
     proc=subprocess.Popen(cmd,env=env,cwd=cwd,stdout=so,stderr=se)
     _,status,usage=os.wait4(proc.pid,0)
     elapsed=time.perf_counter()-start
     proc.returncode=os.waitstatus_to_exitcode(status)
     hashes=[]
     for f in (so,se):
      f.seek(0)
      hashes.append(hashlib.file_digest(f,'sha256').hexdigest())
    paths=[]
    if audit:
     log=subprocess.run(cmd,env=dict(env,TY_LOG='ty_python_semantic::types=debug'),cwd=cwd,stdout=-3,stderr=-1)
     paths=sorted(re.findall(rb"Checking file '([^\n]+)'",log.stderr))
     assert log.returncode==proc.returncode
    out.writerow([name,threads,batch,pair,b,elapsed,usage.ru_maxrss,proc.returncode,*hashes,len(paths),hashlib.sha256(b'\0'.join(paths)).hexdigest()])
    sys.stdout.flush()
