import sys,os,subprocess,json,re,pathlib,hashlib
os.environ['VALGRIND_LIB']='/tmp/v/usr/libexec/valgrind'
def count(cmd):
 a=subprocess.run(['/tmp/v/usr/bin/valgrind','--tool=cachegrind','--log-file=/tmp/vlog','--cachegrind-out-file=/tmp/vr',*cmd],stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
 num=int(re.search(r'^summary: (\d+)',pathlib.Path('/tmp/vr').read_text(),re.M)[1])
 return num,a.returncode,hashlib.sha256(a.stdout).hexdigest()
for n in [100,200]:
 subprocess.run(['gcc','-nostdlib','-static','-x','assembler','-','-o','/tmp/verify'],input=f'.global _start\n_start:\n.rept {n}\nnop\n.endr\nmov $60,%rax\nxor %edi,%edi\nsyscall\n'.encode(),check=True)
 r=count(['/tmp/verify'])
 print(n,r,flush=True)
 assert r[:2]==(n+3,0)
cand,t,*names=sys.argv[1:];os.environ['TY_MAX_PARALLELISM']=os.environ['RAYON_NUM_THREADS']=t
for x in map(json.loads,open('/tmp/freeze.mine')):
 name=x['name']
 if name not in names:continue
 os.chdir('/workspace/proj/'+name)
 for bin in ['fbase',cand,cand,'fbase']:
  print(name,t,bin,*count(['/tmp/'+bin]+x['cmd']),flush=True)
