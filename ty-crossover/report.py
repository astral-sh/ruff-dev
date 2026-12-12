from statistics import median
from pathlib import Path
import json,sys,random,csv
rng=random.Random(11196)
def load(fn):
 return list(map(json.loads,open(fn)))
def pct(a,b):return 100*(b/a-1)
def steal(d):
 a,b=([sum(col) for col in zip(*(map(int,c.split()[1:9]) for c in d[k]))] for k in ('before','after'))
 return 100*(b[-1]-a[-1])/(sum(b)-sum(a))
def batch(b):
 assert b["same"]
 x=b['rows']
 m=[max(row[j][1] for row in x) for j in (0,1)]
 a=[-pct(i[0],j[0]) for i,j in x]
 # circular moving block bootstrap, paired (blocks of 8 preserving order balance)
 samples=sorted(median(a[(k+i)%len(a)] for k in rng.choices(range(len(a)),k=len(a)//8) for i in range(8)) for _ in range(2000))
 v=dict(n=len(x),reduction=b['reduction'],mad_pp=b['mad_pct'],ci_lo=samples[50],ci_hi=samples[1949],ab=median(a[::2]),ba=median(a[1::2]),steal_pct=steal(b),rss_delta=b['delta_kib'],rss_pct=b['rss_pct'],maxrss_delta=m[1]-m[0],maxrss_pct=pct(*m))
 for k,h in enumerate('AB'):
  for i,stat in enumerate(['wall_ms','peak_KiB',None,None,'cpu_ms','voluntary','involuntary']):
   if stat:v[h+'_'+stat]=median(row[k][i] for row in x)
  v[h+'_max_peak_KiB']=m[k]
  v[h+'_busy']=median(row[k][4]/row[k][0] for row in x)
 return v
for c in sys.argv[1:]:
 rows=[]
 ir=Path(c+'.counts')
 counts={}
 if ir.exists():
  for p,b,x in map(json.loads,ir.read_text().splitlines()[2:]):
   counts.setdefault(p,[]).append(x)
 for v,x,y in zip(load(c+'.verify'),load(c+'.1'),load(c+'.2'),strict=True):
  p,t=x['project'],x['threads']
  assert (p,t)==(y['project'],y['threads'])==(v['project'],v['threads'])
  assert v['ok'] and x['warm'][0][2:4]==y['warm'][0][2:4]
  instructions=[]
  if p in counts:
   for i in counts[p]:assert i[1:]==x['warm'][0][2:4]
   if t==4:instructions=[-pct(counts[p][j][0],counts[p][k][0]) for j,k in [(0,1),(3,2)]]
  r=[batch(b) for b in [x,y]]
  rows+= [dict(project=p,threads=t,batch=i+1,**b) for i,b in enumerate(r)]
  print(json.dumps(dict(candidate=c,project=p,t=t,score=min(b["reduction"] for b in r),files=v['validation'][0]['count'],instructions4= instructions,batches=r)))
 with open(c+'.csv','w') as f:
  w=csv.DictWriter(f,rows[0].keys());w.writeheader();w.writerows(rows)
