import os,hashlib,pathlib,subprocess,json,sys
n=sys.argv[1]
target=next(r for r in map(json.loads,open('bigExpr.jsonl'))if r['name']==n)
cmd=next(r['cmd']for r in map(json.loads,open('freeze')) if r['name']==n)
def h(s):return hashlib.sha256(s).hexdigest()
for i in range(24):
 r=subprocess.run(['/tmp/probe',*cmd],cwd='/workspace/proj/'+n,env={**os.environ,'SIZE_ORDER':'1','TY_MAX_PARALLELISM':'4'},capture_output=True)
 result=[r.returncode,len(r.stderr.splitlines()),h(r.stderr),h(r.stdout)]
 print(json.dumps(result),flush=True)
 if result==target['results'][1]:break
else:raise RuntimeError('Full match still outstanding')
