import csv, glob, collections, statistics as st
m=st.median
pairs=collections.defaultdict(list)
for f in sorted(glob.glob('pairs-*.csv')):
 for r in csv.DictReader(open(f)):
  pairs[r['batch'],r['project'],r['threads']].append(r)
assert sum(map(len,pairs.values()))==6820
print('batch,project,threads,pairs,reduction_percent,MAD_pp,base_KiB,candidate_KiB,delta_KiB,delta_pct')
for key, rows in pairs.items():
 assert {int(r['index']) for r in rows}==set(range(len(rows)))
 ratios=[float(r['candidate_ms'])/float(r['base_ms']) for r in rows]
 med=m(ratios)
 a,b=[m(int(r[k+'_peak_KiB'])for r in rows)for k in ('base','candidate')]
 print(*key,len(rows),100*(1-med),100*m(abs(x-med)for x in ratios),a,b,b-a,100*(b/a-1),sep=',')
