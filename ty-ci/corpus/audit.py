"""Cross-project correctness and peak RSS audit. No timing claims."""
import json,re,os,sys,tempfile,pathlib,hashlib,subprocess as sp
cand=sys.argv[1]
filters=sys.argv[2:]
out=pathlib.Path('/workspace/tfaudit/corpus_'+cand)
out.mkdir(exist_ok=True)
cases={p['name']:p for p in map(json.loads,open('/workspace/tfaudit/freeze'))}
order=json.load(open("/workspace/tfaudit/audit-order.json"))
if cand=='p6' and not filters and os.getenv("CHECK_THREADS")=='4' and pathlib.Path('p6.early').exists():
 import time
 while not pathlib.Path('p6.earlydone').exists():time.sleep(8)
 rows=list(open('p6.early'))
 assert [json.loads(r)['name'] for r in rows]==order[:48]
 print(''.join(rows),end='',flush=True)
 start=48
else:start=0
for i,n in enumerate(order):
 if i<start:continue
 if filters and n not in filters:continue
 if i%int(os.getenv('SHARDS',1))!=int(os.getenv('SHARD',0)):continue
 p=cases[n]
 d='/workspace/proj/'+n
 for t in map(int,os.environ.get('CHECK_THREADS','1 4').split()):
  config=dict(os.environ,TY_MAX_PARALLELISM=str(t),RAYON_NUM_THREADS=str(t))
  row=dict(name=n,threads=t,order=['sbase',cand][::1 if i%2==0 else -1])
  for b in row['order']:
   f=out/f'{n}.{t}.{b}'
   command=['/workspace/tfaudit/'+b,*p['cmd']]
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
  row['ok']=row['sbase']==row[cand] and row['sbase']['count']>0 and row['sbase']['rc']in (0,1)
  row['delta_kib']=row[cand+'_kib']-row['sbase_kib']
  row['pct']=100*row['delta_kib']/row['sbase_kib']
  print(json.dumps(row),flush=True)
