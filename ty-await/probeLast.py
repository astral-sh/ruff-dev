import hashlib,os,subprocess,json
from pathlib import Path
def h(xs):return hashlib.sha256(xs).hexdigest()
for p in map(json.loads,open('freeze')):
 n=p['name']
 if n not in ('openai-python','prefect','langchain','langflow','open-webui','airflow','salt','ComfyUI'):continue
 results=[]
 for env in [{"SIZE_ORDER":"1"},{}]:
  x=subprocess.run(['/tmp/probe',*p['cmd']],env={**os.environ,**env,'TY_MAX_PARALLELISM':'4'},cwd='/workspace/proj/'+n,capture_output=True)
  path=Path('/tmp/%s.%d.expr'%(n,len(env)))
  path.write_bytes(x.stderr)
  results.append([x.returncode,len(x.stderr.splitlines()),h(x.stderr),h(x.stdout)])
  assert x.returncode in (0,1) and x.stderr.startswith(b'expr ')
 print(json.dumps(dict(name=n,same=results[0]==results[1],results=results)),flush=True)
