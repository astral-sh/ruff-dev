"""Summarize separately collected full-check evidence. Run next to the JSONL files."""
import csv, pathlib,json,statistics as s,sys
p=pathlib.Path(__file__).resolve().parent
mode=sys.argv[1]
def records(files):
 for f in files:
  yield from map(json.loads,(p/f).read_text().splitlines())
def timed(t):
 return list(records(['focus.%s.%s'%(t,i) for i in [1,2]]))
w=csv.writer(sys.stdout,lineterminator='\n')
if mode=='rss':
 w.writerow(('project','threads','base_KiB','candidate_KiB','delta_KiB','delta_pct','pairs'))
 rs={(r['project'],r['threads']):[(r['baseline'][1],r['candidate'][1])] for r in records(['focus.mem'])}
 for r in records(['focus.recheck','focus.wheel']):
  rs[r['project'],r['threads']]=[(a[1],b[1]) for a,b in r['rows']]
 for t in [1,4]:
  rs['numpy',t]=[(a[1],b[1]) for r in timed(t) for a,b in r['rows']]
 for name in sorted(rs):
  samples=rs[name]
  a,b=map(s.median,zip(*samples))
  w.writerow([*name,a,b,b-a,round(100*(b/a-1),3),len(samples)])
elif mode=='wall':
 w.writerow(('threads','batch','base_median_ms','candidate_median_ms','median_paired_reduction_pct','MAD_pp','RSS_delta_KiB','RSS_delta_pct','identical'))
 for t in [1,4]:
  for i,r in enumerate(timed(t),1):
   a,b=(s.median(row[k][0] for row in r['rows']) for k in [0,1])
   w.writerow([t,i,*(round(x,3) for x in (a,b,r['reduction'],r['mad_pct'],r['delta_kib'],r['rss_pct'])),r['same']])
elif mode=='verify':
 rs=list(records(['focus.valid','focus.xvalid']))
 for t in [1,4]:
  checks=[r for r in rs if r['threads']==t]
  print(t,len(checks),sum(r['validation'][0]['count'] for r in checks),[r['project'] for r in checks if not r['ok']])
 for r in records(['focus.mem']):
  if not r['ok']:print('native mismatch',r['project'],r['threads'])
