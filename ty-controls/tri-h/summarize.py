from statistics import median as m
from collections import defaultdict
import json,sys,csv
d=defaultdict(list)
for l in open(sys.argv[1]):
 row=json.loads(l)
 a=row.pop('base')
 b=next(iter(row.values()))
 if a['pair']>=0:d[a['project'],a['threads'],a['batch']].append([a['ns']/1e6,b['ns']/1e6,b['ns']/a['ns'],a['KiB'],b['KiB']])
w=csv.writer(sys.stdout)
w.writerow('name workers batch pairs base_ms candidate_ms reduction_pct MAD_pp base_KiB candidate_KiB delta_KiB delta_pct'.split())
for key,pairs in sorted(d.items()):
 a,b,r,c,e=map(m,zip(*pairs))
 w.writerow([*key,len(pairs),a,b,100*(1-r),100*m([abs(p[2]-r) for p in pairs]),c,e,e-c,100*(e/c-1)])
