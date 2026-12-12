import os,hashlib,pathlib,subprocess,json,sys
n=sys.argv[1]
target=next(r for r in map(json.loads,open('bigExpr.jsonl'))if r['name']==n)
cmd=next(r['cmd']for r in map(json.loads,open('freeze')) if r['name']==n)
def h(s):return hashlib.sha256(s).hexdigest()
a=open(n+'.1.expr','rb').readlines()
b=open(n+'.0.expr','rb').readlines()
diff=[i for i,(x,y) in enumerate(zip(a,b)) if x!=y]
assert len(a)==len(b)
left=set(diff)
for t in (1,2,3,4,4,4,2,3,4,4,4,4,3,2,4,4,4,4,4,4):
 r=subprocess.run(['/tmp/probe',*cmd],cwd='/workspace/proj/'+n,env={**os.environ,'SIZE_ORDER':'1','TY_MAX_PARALLELISM':str(t)},capture_output=True)
 obs=r.stderr.splitlines(True)
 assert len(obs)==len(b)
 newer={i for i in diff if obs[i]==b[i]}
 left-=newer
 print(json.dumps(dict(threads=t,code=r.returncode,err=h(r.stderr),out=h(r.stdout),diffTotal=len(diff),match=len(newer),remaining=len(left),allAgree=obs==b)),flush=True)
 if obs==b or len(newer)==len(diff):break
else:
 assert not left
