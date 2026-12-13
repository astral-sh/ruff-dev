from collections import defaultdict
from statistics import median
import sys,csv
data=defaultdict(lambda:defaultdict(dict))
for f in sys.argv[1:]:
 for r in csv.DictReader(open(f)):
  if r['pair']=='-1':continue
  data[r['name'],r['threads'],r['batch']][r['pair']][r['binary']]=r
w=csv.writer(sys.stdout)
w.writerow([*'name threads batch pairs base_ms cand_ms reduction_pct ratio_mad_pct base_KiB cand_KiB delta_KiB delta_pct valid'.split()])
for k, pairs in data.items():
 valid=all(all(len({r[f] for r in p.values()})==1 for f in ('exit','stdout_sha','stderr_sha','files_sha','files')) and p['base']['exit'] in ('0','1') and (k[-1]!='audit' or int(p['base']['files'])>0) for p in pairs.values() if len(p)==2)
 times=[];rss=[]
 for p in pairs.values():
  if len(p)!=2:continue
  b=p.pop('base');c=next(iter(p.values()))
  times.append([float(r['seconds'])*1e3 for r in (b,c)]);rss.append([int(r['kib']) for r in (b,c)])
 if not times: continue
 ratios=[c/b for b,c in times]
 br,cr=map(median,zip(*rss))
 w.writerow([*k,len(times),*[round(x,3) for x in [*map(median,zip(*times)),100*(1-median(ratios)),100*median(abs(r-median(ratios)) for r in ratios),br,cr,cr-br,100*(cr/br-1)]],valid])
