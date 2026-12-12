import json,pathlib,re
p=pathlib.Path('/workspace/proj/fastapi/fastapi')
files=sorted(p.rglob("*.py"),key=lambda p:-p.stat().st_size)
assert len(files)==54
awaits={i:f.read_bytes()[:32768].count(b'await ')for i,f in enumerate(files)}
writes={i:len(re.findall(rb"^[ \t]*self\.[A-Za-z0-9_]+[ \t]*(?:=(?!=)|:)",f.read_bytes()[:32768],re.M))for i,f in enumerate(files)}
def A(order):
 top=sorted(order[1:16],key=lambda i:-awaits[i])[:3]
 top=set(i for i in top if awaits[i])
 return order[:1]+[i for i in order if i in top]+[i for i in order[1:] if i not in top]
def G(order):
 threshold=sum(writes[i]for i in order[:4])
 picks=sorted(order[1:16],key=lambda i:-writes[i])[:2]
 picks=[i for i in picks if writes[i]>threshold]
 return order[:1]+picks+[i for i in order[1:] if i not in picks]
base=list(range(len(files)))
for k in [base,A(base),G(base),A(G(base)),G(A(base))]:
 print(k[:4],[str(files[i].relative_to(p))for i in k[:4]])
print(G(A(base))==A(base))
definitions=[sum(1 for line in f.read_bytes()[:32768].splitlines() if line.startswith((b'class ',b'type ')) or re.match(rb'[a-zA-Z0-9_]+\s*[:=]',line)) for f in files[:16]]
k=[0]+sorted(range(1,16),key=lambda i:-definitions[i])[:3]
print("#104",k,[str(files[i].relative_to(p))for i in k])
