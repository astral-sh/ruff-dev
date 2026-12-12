import sys,os,random,subprocess,tempfile,time,pathlib,json,hashlib
rand=random.Random(123)
ns=time.perf_counter_ns
os.sched_setaffinity(0,[4])
for p in ['uvicorn','fastapi']:
 expected=next(d['validation'][0]['stdout'] for d in map(json.loads,open('entropy/await106.verify')) if d['project']==p)
 for i in range(-1,80):
  for b in ('rbase','await106')[::(-1 if i%2 else 1)]:
   with tempfile.TemporaryFile() as out:
    start=ns()
    child=subprocess.Popen(['taskset','-c','0-3','/tmp/'+b,'check','--python','.venv',p],cwd='proj/'+p,env={**os.environ,'TY_MAX_PARALLELISM':'4','RAYON_NUM_THREADS':'4'},stdout=out,stderr=subprocess.STDOUT)
    path=pathlib.Path('/proc')/str(child.pid)/'task'
    states=[]
    while child.poll() is None:
     a=ns();run=threads=0
     for thread in path.iterdir():
      if int(thread.name)==child.pid:continue
      try:stat=(thread/'stat').read_bytes()
      except (FileNotFoundError,ProcessLookupError):continue
      if b'ctrl-c' in stat.lower():continue
      threads+=1
      run+=stat.rsplit(b') ',1)[1].startswith(b'R')
     states.append([(a+ns())//2-start,run,threads])
     time.sleep(rand.uniform(.002,.005))
    end=ns()-start
    out.seek(0);assert child.returncode==1 and hashlib.file_digest(out,'sha256').hexdigest()==expected
   print(json.dumps([p,i,b,end,states]),flush=True)
