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
 subprocess.run(['/workspace/base','check',str(p)],env=dict(os.environ,TY_MAX_PARALLELISM='1'))
