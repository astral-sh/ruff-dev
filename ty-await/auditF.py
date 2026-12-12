"""Cross-project correctness and peak RSS audit. No timing claims."""
import json,re,os,sys,tempfile,pathlib,hashlib,subprocess as sp
cand=sys.argv[1]
filters=sys.argv[2:]
out=pathlib.Path('/tmp/corpus_'+cand)
out.mkdir(exist_ok=True)
cases={p['name']:p for p in map(json.loads,open('/tmp/freeze'))}
order=json.load(open("/tmp/audit-order.json"))
def initial_order(paths):
 def size(path):
  return 0 if path.suffix.lower()=='.ipynb' else path.stat().st_size
 files=sorted([pathlib.Path(os.fsdecode(p))for p in paths],key=size,reverse=True)[:16]
 if len(files)<=4:return None
 counts=[f.open('rb').read(32768).count(b'await ') if size(f) else 0 for f in files]
 picks=[0]+sorted(sorted([i for i in range(1,len(counts))if counts[i]],key=lambda i:-counts[i])[:3])
 picks=(picks+[i for i in range(len(files))if i not in picks])[:4]
 return dict(indices=picks,original=[str(f)for f in files[:4]],selected=[str(files[i])for i in picks])

for i,n in enumerate(order):
 if filters and n not in filters:continue
 p=cases[n]
 d='/workspace/proj/'+n
 for t in map(int,os.environ.get('CHECK_THREADS','1 4').split()):
  config=dict(os.environ,TY_MAX_PARALLELISM=str(t),RAYON_NUM_THREADS=str(t))
  row=dict(name=n,threads=t,order=['fbase',cand][::1 if i%2==0 else -1])
  for b in row['order']:
   f=out/f'{n}.{t}.{b}'
   command=['/tmp/'+b,*p['cmd']]
   with f.open('wb') as stdout, tempfile.TemporaryFile() as stderr:
    proc=sp.Popen(command,cwd=d,env=config,stdout=stdout,stderr=stderr)
    _,rc,rusage=os.wait4(proc.pid,0)
    proc.returncode=os.waitstatus_to_exitcode(rc)
    stderr.seek(0);err=stderr.read();stdout.write(err)
   with f.open('rb') as data: h=hashlib.file_digest(data,'sha256').hexdigest()
   file_check=sp.run(command,cwd=d,env=dict(config,TY_LOG='ty_python_semantic::types=debug'),stdout=sp.DEVNULL,stderr=sp.PIPE)
   paths=sorted(re.findall(rb"Checking file '([^\n]+)'",file_check.stderr))
   row[b]=dict(rc=proc.returncode,debug_rc=file_check.returncode,output=h,count=len(paths),files=hashlib.sha256(b'\0'.join(paths)).hexdigest())
   row[b+'_kib']=rusage.ru_maxrss
  if t==4:
   try:row['predicted_order']=initial_order(paths)
   except Exception as error:row['order_error']=str(error)
  row['ok']=row['fbase']==row[cand] and row['fbase']['count']>0 and row['fbase']['rc']in (0,1)
  row['delta_kib']=row[cand+'_kib']-row['fbase_kib']
  row['pct']=100*row['delta_kib']/row['fbase_kib']
  print(json.dumps(row),flush=True)
