import collections,sys,json,random,statistics as st
M=st.median;R=random.Random(77)
D=collections.defaultdict(lambda: collections.defaultdict(list))
for file in sys.argv[1:]:
 for d in map(json.loads,open(file)):
  b=d.pop('base'); k,a=d.popitem()
  if b['pair']<0:continue
  rgroup=(b['project'],b['threads'],b['batch'],k)
  D[rgroup][(b['exe'],b['block'])].append((100*(1-a['ns']/b['ns']),100*(1-a['cpu_s']/b['cpu_s']),100*(a['cpu_s']/a['ns']*b['ns']/b['cpu_s']-1),a['nvcsw']-b['nvcsw']))
print('Warmed block-bootstrap intervals with block resampling within each baseline inode. 2000 samples, seed 77. Numerical values shown as percent except context switch deltas (counts).')
for group,byblock in sorted(D.items()):
 print(*group)
 roles=[sorted(pair for pair in byblock if pair[0]==p) for p in ('pres-left','pres-right')]
 def med(bs,f):
  return M(e[f] for b in bs for e in byblock[b])
 for i,l in enumerate(['wall reduction','CPU-time reduction','CPU utilization increase','voluntary switches delta']):
  s=sorted(med(sum([R.choices(a,k=len(a)) for a in roles],[]),i) for _ in range(2000))
  print(l,'estimate %.3f interval [%.3f,%.3f] base-left %.3f base-right %.3f'%(med(byblock,i),s[50],s[-51],med(roles[0],i),med(roles[1],i)))
