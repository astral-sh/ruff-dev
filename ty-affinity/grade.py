import statistics,json
for t in [1,4]:
 rows=[[x for x in map(json.loads,open(f)) if x.get('block',-1)>=0 and x['t']==t] for f in ['b1','b2']]
 assert all(len(batch)=={1:60,4:320}[t] for batch in rows)
 reduction=[100*(1-statistics.median(r['cand'][0]/r['base'][0] for r in batch)) for batch in rows]
 counts=[int(line.split()[-1]) for line in open('counts') if line.startswith(str(t)+' ')]
 assert len(counts)==4
 print(t, min(reduction),reduction,counts,[100*(1-counts[c]/counts[b]) for c,b in ((1,0),(2,3))])
