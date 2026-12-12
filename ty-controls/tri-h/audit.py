from bench import *
import re
os.environ['TY_LOG']='ty_python_semantic::types=debug'
for n in sys.argv[2:]:
 ref=None
 for t in [1,4]:
  for exe in ['base',sys.argv[1]]:
   r=check(n,exe,t,-1,-1)
   files=sorted(re.findall("Checking file '([^']+)'",(W/'projects'/(n+'-'+exe+'.err')).read_text()))
   assert files,(n,exe)
   row=(files,r['status'],r['out'])
   if ref==None:ref=row
   print(json.dumps([n,t,exe,files,r['status'],r['out'],row==ref]),flush=True)
