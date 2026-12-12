import numpy as np,json
for file in ['b1','b2']:
 for t in [1,4]:
  rows=[r for r in map(json.loads,open(file)) if r['t']==t and r.get('block',-1)>=0]
  for pct in [50,95,99,100]:
   a,b=[np.percentile([r[n][1] for r in rows],pct,method='inverted_cdf') for n in ('base','cand')]
   print(file,t,pct,a,b,b-a,round(100*(b/a-1),3))
