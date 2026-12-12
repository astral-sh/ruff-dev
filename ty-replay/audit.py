"""Native diagnostic/RSS comparison and separate debug checked file sets.
Run 'python audit.py bundled >audit.jsonl' after setup.py.
"""
from pathlib import Path
import re,os,sys,json,hashlib,subprocess
c,*names=sys.argv[1:]
root=Path("/workspace")
out=root/'audit'
out.mkdir(exist_ok=True)
cases={r['name']:r for r in map(json.loads,open('orig/freeze'))}
def sha(path):
 with path.open('rb') as f:
  return hashlib.file_digest(f,'sha256').hexdigest()
def check(binary):
 env=dict(os.environ,TY_MAX_PARALLELISM=str(t),RAYON_NUM_THREADS=str(t))
 cmd=[str(root/binary),*cases[name]['cmd']]
 cwd=root/'proj'/name
 dest=out/f'{name}_{t}_{binary}'
 stderr=Path(str(dest)+'.err')
 with dest.open('wb') as a,stderr.open('wb') as b:
  p=subprocess.Popen(cmd,cwd=cwd,env=env,stdout=a,stderr=b)
  _,rc,usage=os.wait4(p.pid,0)
  p.returncode=os.waitstatus_to_exitcode(rc)
 sig=[p.returncode,sha(dest),sha(stderr)]
 env['TY_LOG']='ty_python_semantic::types=debug'
 paths=[]
 with subprocess.Popen(cmd,cwd=cwd,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE) as proc:
  for line in proc.stderr:
   if m:=re.search(rb"Checking file '([^\n]+)'",line):
    paths.append(m.group(1))
 paths.sort()
 assert paths and len(paths)==len(set(paths))
 files=Path(str(dest)+'.files')
 files.write_bytes(b'\0'.join(paths))
 return sig+[proc.returncode,len(paths),sha(files)],usage.ru_maxrss
for i,name in enumerate(names or json.load(open('orig/audit-order.json'))):
 for t in (1,4):
  order=['base',c][::1 if i%2 else -1]
  vals={b:check(b) for b in order}
  a,x=vals['base']
  b,y=vals[c]
  print(json.dumps(dict(name=name,t=t,order=order,base=a,candidate=b,base_kib=x,candidate_kib=y,delta=y-x,pct=100*(y/x-1),ok=a==b and a[0]==a[3] and a[0] in (0,1))),flush=True)
