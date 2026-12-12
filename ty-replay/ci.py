import json, sys, statistics as s, random
rand=random.Random(1110)
for r in map(json.loads,sys.stdin):
 x=[100*(1-b[0]/a[0]) for a,b in r['pairs']]
 assert len(x)%2==0
 blocks=list(zip(*[iter(x)]*2))
 draws=sorted(s.median(item for pair in rand.choices(blocks,k=len(blocks)) for item in pair) for _ in range(2000))
 print(r['project'],r['t'],r['batch'],*[round(v,3) for v in [s.median(x),draws[50],draws[1949]]])
