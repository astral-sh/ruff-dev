"""Auxiliary within-block comparison. Not a score."""
import random,json,statistics as s
rng=random.Random(777)
rows=list(map(json.loads,open('more.jsonl')))
for x,y in zip(rows[::2],rows[1::2]):
 assert (x['batch'],x['t'])==(y['batch'],y['t'])
 assert (x['candidate'],y['candidate'])==('bundled','await')
 d=[100*(1-(b[0]*c[0])/(a[0]*e[0])) for (a,b),(c,e) in zip(x['pairs'],y['pairs'])]
 blocks=[d[i:i+4] for i in range(0,len(d),4)]
 boot=sorted(s.median(a for block in rng.choices(blocks,k=len(blocks)) for a in block) for _ in range(2000))
 print(x['batch'],x['t'],*[round(v,3)for v in [s.median(d),boot[50],boot[1949]]])
