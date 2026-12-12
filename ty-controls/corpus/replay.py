from concurrent.futures import ThreadPoolExecutor
import os,json,subprocess as sp,pathlib as pl,sys
p=json.load(open('corpus/env.json'))
os.environ.update(UV_NO_CONFIG="1",CC='gcc',LDSHARED='gcc -shared',UV_CACHE_DIR='/workspace/cache')
def setup(name):
 a=p[name]; d=pl.Path('/workspace/projects')/name
 d.mkdir(exist_ok=True); log=open(str(d)+'.log','w')
 def run(*cmd):
  return sp.check_output(cmd,cwd=d,stderr=log,text=True)
 try:
  if not (d/'.git').exists():
   run('git','init')
  if not (d/'.git/FETCH_HEAD').exists():
   run('git','fetch','--depth=1',a['github_url'],a['sha'])
   run('git','checkout','FETCH_HEAD')
  assert run('git','rev-parse','HEAD').strip()==a['sha']
  if not (d/'.venv').exists():run("uv","venv","--python","3.12.14",".venv")
  req=d.parent/(name+'.lock')
  req.write_text('\n'.join(a['freeze']))
  run('uv','--no-config','pip','install','--python','.venv/bin/python','--no-deps',*(['--torch-backend','cpu'] if name=='ComfyUI' else []),'--no-sources','-r',str(req))
  assert set(run('uv','pip','freeze','--python','.venv/bin/python').splitlines())==set(a['freeze'])
  assert run('.venv/bin/python','--version').strip()==a['python']
  assert all((d/v).exists() for v in a.get('check_paths',['.']))
  print(name, "ok",flush=True)
 except Exception as e:print(name,str(e),flush=True)
list(ThreadPoolExecutor(3).map(setup,sys.argv[1:] or p))
