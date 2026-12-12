import json,numpy as np,sys
rng=np.random.default_rng(123)
# Exchange masks within complete blocks. Preserve time order, per-order
# trends, and joint observation of each AB and BA.
for t in (4,1):
 x=[]
 for batch in (1,2):
  d=[r for r in map(json.loads,open('b'+str(batch))) if r.get('block',-1)>=0 and r['t']==t]
  x+=sorted(d,key=lambda r:(r['block'],r['k'],(batch+r['i'])%2))
 raw=np.array([[r['base'][0],r['cand'][0]] for r in x]).reshape(-1,5,2,2)
 def stat(arr):
  reduction=np.median(100*(1-arr[:,:,:,1]/arr[:,:,:,0]),axis=(0,2))
  speed=np.median(arr,axis=(0,2,3))
  return np.array([np.ptp(reduction),100*(speed.max()/speed.min()-1)])
 observed=stat(raw)
 iters=9999
 # select a fresh random permutation of the five affinity assignments per block
 exceed=np.zeros(2)
 for i in range(iters):
  idx=np.argsort(rng.random(raw.shape[:2]),axis=1)
  sim=raw[np.arange(len(raw))[:,None],idx]
  exceed+=stat(sim)>=observed
 print(t,'threads. Observed across-mask paired improvement range (pp), absolute latency spread (%):',observed,'randomization p',(1+exceed)/(1+iters))
