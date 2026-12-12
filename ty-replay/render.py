import csv,sys
from collections import defaultdict
out=defaultdict(list)
for file in sys.argv[1:]:
 for row in csv.DictReader(open(file)):
  out[(file.split('.')[0],row['name'],row['t'])].append(row)
print('| Data | Project | Threads | Pairs per batch | Wall reductions (%) | Score (%) | MAD (pp) | Median peak change (KiB) | Peak change (%) |')
print('|---|---|---:|---:|---|---:|---|---|---|')
for key,rs in out.items():
 assert len(rs)==2
 def pair(field):return ' / '.join(str(float(r[field])) for r in rs)
 print('',*key,rs[0]['pairs'],pair('gain%'),min(float(r['gain%']) for r in rs),pair('MADpp'),pair('deltaKiB'),pair('delta%'),'',sep=' | ')
