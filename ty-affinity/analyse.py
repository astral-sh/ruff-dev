import json,sys,numpy as np,csv
rng=np.random.default_rng(47)
w=csv.writer(sys.stdout)
w.writerow(['batch','threads','mask','n','base_ms','cand_ms','reduction_%','low95','high95','mad_pp','base_rss_kib','cand_rss_kib','delta_kib','delta_%','max_base','max_cand','base_cpu_wall','cand_cpu_wall','base_nvcsw','cand_nvcsw','base_cpu_ms','cand_cpu_ms','capacity_ms_saved','cpu_ms_saved','unused_capacity_ms_saved'])
for f in sys.argv[1:]:
 d=[json.loads(l) for l in open(f)]
 for t in [1,4]:
  rows=[x for x in d if x.get('block',-1)>=0 and x['t']==t]
  if not rows: continue
  blocks=len(rows)//10
  # contiguous blocks each contain every mask and order
  draws=rng.integers(0,blocks,(5000,blocks))
  for k in [-1,0,1,2,3,4]:
   x=[r for r in rows if r['block']<blocks and (k==-1 or r['k']==k)]
   a,b=[np.array([r[n] for r in x]).T for n in ('base','cand')]
   med=np.median
   benefit=100*(1-b[0]/a[0])
   boot=benefit.reshape(blocks,-1)[draws]
   ci=np.percentile(med(boot,axis=(1,2)),[2.5,97.5])
   delta=med(b[1])-med(a[1])
   cap=t*np.mean(a[0]-b[0])
   used=np.mean(a[2]-b[2])
   vals=[med(a[0]),med(b[0]),med(benefit),*ci,med(abs(benefit-med(benefit))),med(a[1]),med(b[1]),delta,100*delta/med(a[1]),max(a[1]),max(b[1]),med(a[2]/a[0]),med(b[2]/b[0]),med(a[3]),med(b[3]),med(a[2]),med(b[2]),cap,used,cap-used]
   w.writerow([f,t,k,len(x),*[round(v,5) for v in vals]])
