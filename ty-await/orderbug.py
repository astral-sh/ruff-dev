import os,hashlib,pathlib,subprocess,json
src='''class B:
    def __init__(self, x):
        self.x = x
class C(B):
    def prep(self):
        if not isinstance(self.x, str):
            self.x = [v for v in self.x]
'''
use='''def use(c: "C"):
    c.x.model
'''
p=pathlib.Path('/tmp/mini.py')
for s in [src+use,use+src]:
 p.write_text(s)
 subprocess.run(['/tmp/base','check',str(p)],env=dict(os.environ,TY_MAX_PARALLELISM='1'))
a=next(r for r in map(json.loads,open('/tmp/moreVal')) if r['name']=='django')
print('target',a['async']['output'],'ref',a['base']['output'],flush=True)
for t in [4,4,1,4,4,4,4,4,4,4]:
 r=subprocess.run(['/tmp/base','check','--python','.venv','django'],cwd='/workspace/proj/django',env=dict(os.environ,TY_MAX_PARALLELISM=str(t)),capture_output=True)
 h=hashlib.sha256(r.stdout+r.stderr).hexdigest()
 print(t,r.returncode,h,flush=True)
 if h==a['async']['output']:break
