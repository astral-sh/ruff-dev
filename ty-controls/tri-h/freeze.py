from setup import *
import hashlib
for n in set(r[0] for r in map(json.loads,open(sys.argv[1]+'.audit'))):
 d=pl.Path('projects')/n
 def run(*cmd):return sp.check_output(cmd,text=True,cwd=d).strip()
 assert not run('git','diff','HEAD','--name-only')
 assert run('git','rev-parse','HEAD')==p[n]['sha']
 assert run('.venv/bin/python','--version')==p[n]['python']
 assert set(run('uv','--no-cache','pip','freeze','--python','.venv/bin/python').splitlines())==set(p[n]['freeze'])
 print(n,p[n]['sha'],p[n]['python'])
