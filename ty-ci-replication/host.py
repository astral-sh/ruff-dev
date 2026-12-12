import statistics as st,json,random
rng=random.Random(123)
def bounds(xs):
 chunks=[xs[i:i+4] for i in range(0,len(xs),4)]
 reps=sorted(st.median([x for chunk in rng.choices(chunks,k=len(chunks)) for x in chunk]) for _ in range(4096))
 return tuple(round(z,3) for z in (st.median(xs),reps[102],reps[-103]))
for batch in [1,2]:
 for r in map(json.loads,open(f'd.{batch}')):
  if r['threads']!=4:continue
  for key in ['rows','aa']:
   pairs=r[key]
   print(batch,r['project'],key)
   for name,fn in [('wall reduction %',lambda a,b:100*(1-b[0]/a[0])),('CPU reduction %',lambda a,b:100*(1-b[4]/a[4])),('utilization pp',lambda a,b:25*(b[4]/b[0]-a[4]/a[0])),('vc switches',lambda a,b:b[5]-a[5]),('invc switches',lambda a,b:b[6]-a[6]),('steal pp',lambda a,b:100*(b[8]/b[7]-a[8]/a[7]))]:
    print(name,*bounds([fn(*p) for p in pairs]))
   for i in [0,1]:
    print('base' if i==0 else 'candidate','aggregate steal %',100*sum(p[i][8] for p in pairs)/sum(p[i][7] for p in pairs),'throttled processes',sum(p[i][9]>0 for p in pairs))
