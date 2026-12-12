import json,random,sys,csv
from statistics import median as m
from collections import defaultdict
d=defaultdict(list)
for row in map(json.loads,open(sys.argv[1])):
 bf=next(iter(row))=='base'
 a=row.pop('base')
 b=next(iter(row.values()))
 if a['pair']<0:continue
 d[a['project'],a['threads'],a['batch']].append((bf,100*(1-b['ns']/a['ns']),100*(1-b['cpu_s']/a['cpu_s']),a['steal_ticks'],b['steal_ticks']))
w=csv.writer(sys.stdout);r=random.Random(0)
w.writerow('name workers batch score_pct ci_low ci_high baseline_first candidate_first cpu_reduction_pct B_median_cpu_stolen_ticks C_median_cpu_stolen_ticks'.split())
for k,obs in d.items():
 bf=[a[1] for a in obs if a[0]]
 cf=[a[1] for a in obs if not a[0]]
 # Resample adjacent AB/BA blocks to preserve the balanced experiment.
 blocks=[obs[i:i+2] for i in range(0,len(obs),2)]
 samp=sorted(m(a[1] for pair in r.choices(blocks,k=len(blocks)) for a in pair) for _ in range(2000))
 w.writerow([*k,m(bf+cf),samp[50],samp[-51],m(bf),m(cf),*[m(a[i] for a in obs) for i in (2,3,4)]])
