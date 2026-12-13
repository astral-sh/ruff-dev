import json,sys,statistics as st,glob
b=sys.argv[1]; inputs=glob.glob(b+'.audit1.?')+glob.glob(b+'.audit4')
rows=[r for name in inputs for r in map(json.loads,open(name))]
cols=['name','threads','count','rc','ok','sbase_kib', b+'_kib', 'delta_kib','pct']
with open(b+'.rss.tsv','w') as out:
 print(*cols,file=out,sep='\t')
 for r in sorted(rows,key=lambda r:(r['name'],r['threads'])):
  r.update(count=r['sbase']['count'],rc=r['sbase']['rc'],pct=round(r['pct'],3))
  print(*(r[k] for k in cols),sep='\t',file=out)
for t in (1,4):
 q=[r for r in rows if r['threads']==t]
 if q:
  print(t,len(q),sum(r['count'] for r in q),[r['name'] for r in q if not r['ok']])
  print("Peak RSS median change",st.median(r['pct'] for r in q))
  print("Percent increases", sorted(((r['pct'],r['name']) for r in q),reverse=True)[:6])
