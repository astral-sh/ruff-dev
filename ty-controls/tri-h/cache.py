from setup import *
import hashlib,re
os.environ.update(VALGRIND_LIB='/tmp/v/usr/libexec/valgrind',TY_MAX_PARALLELISM="4")
for n in sys.argv[2:]:
 for i in range(2):
  exes=['base',sys.argv[1]]
  for exe in exes[::(-1 if i else 1)]:
   args=['/workspace/'+('tri-base' if exe=='base' else exe),'check','--python','.venv',*p[n].get('check_paths',['.'])]
   r=sp.run(['/tmp/v/usr/bin/valgrind','--tool=cachegrind','--log-file=/tmp/log-'+n,'--cachegrind-out-file=/tmp/count-'+n,*args],cwd='/workspace/projects/'+n,capture_output=True)
   ir=int(open("/tmp/count-"+n).read().rsplit("summary:",1)[1].strip())
   print(n,i,exe,ir,r.returncode,hashlib.sha256(r.stdout).hexdigest(),hashlib.sha256(r.stderr).hexdigest(),flush=True)
