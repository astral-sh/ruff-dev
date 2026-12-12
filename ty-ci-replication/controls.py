import statistics as st,json
D={}
for batch in [1,2]:
 for r in map(json.loads,open(f'd.{batch}')):
  if r['threads']!=4: continue
  ratios=[b[0]/a[0] for a,b in r['aa']]
  mem=[st.median(x[i][1] for x in r['aa']) for i in (0,1)]
  D.setdefault(r['project'],[]).append(dict(v=100*(1-st.median(ratios)),mad=100*st.median(abs(x-st.median(ratios)) for x in ratios),dk=mem[1]-mem[0],dp=100*(mem[1]/mem[0]-1),peaks=mem))
print(json.dumps(D))
