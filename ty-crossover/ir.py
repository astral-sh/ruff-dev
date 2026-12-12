import subprocess as sp,sys,json,hashlib,os
vg=['/tmp/vg/usr/bin/valgrind','--tool=cachegrind','--cache-sim=no','--branch-sim=no','--cachegrind-out-file=/tmp/ir','--log-file=/tmp/vlog']
os.environ['VALGRIND_LIB']='/tmp/vg/usr/libexec/valgrind'
def count(cmd,cwd='/tmp',slot=0):
 vgslot=vg[:-2]+[x+'br'+str(slot) for x in vg[-2:]]
 p=sp.run(vgslot+cmd,cwd=cwd,stdout=sp.PIPE,stderr=sp.STDOUT)
 with open('/tmp/irbr'+str(slot)) as f:
  ir=int(next(x for x in f if x.startswith('summary:')).split()[1])
 return (ir,p.returncode,hashlib.sha256(p.stdout).hexdigest())
for n in [10000,20000]:
 open('/tmp/k.S','w').write(f'.global _start\n_start: mov ${n},%ecx\n1: dec %ecx\njnz 1b\nmov $60,%eax\nxor %edi,%edi\nsyscall\n')
 sp.check_call(['cc','-nostdlib','-static','/tmp/k.S','-o','/tmp/k'])
 ir=count(['/tmp/k'])[0]
 print(n,ir,flush=True)
 assert ir==2*n+4
cand,*names=sys.argv[1:]
for p in map(json.loads,open('replaybr/freeze')):
 if p['name'] not in names:continue
 os.environ['TY_MAX_PARALLELISM']=os.environ['RAYON_NUM_THREADS']='4'
 import concurrent.futures
 # Independent processes overlap only during instruction counts.
 with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
  jobs=[(b,pool.submit(count,['/tmp/'+b,*p['cmd']],'/workspace/proj/'+p['name'],i)) for i,b in enumerate(('br',cand,cand,'br'))]
  for b,job in jobs: print(json.dumps([p['name'],b,job.result()]),flush=True)
