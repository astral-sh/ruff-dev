import glob,json,statistics as st
for f in glob.glob('trip[14].[12]'):
 t=int(f[-3])
 x=list(map(json.loads,open(f)))
 for k in ('async','g'):
  warm,*rows=[[batch['base'],batch[k]]for batch in x]
  ratios=[b[0]/a[0]for a,b in rows];m=st.median
  mem=[m(r[i][1]for r in rows)for i in (0,1)]
  d=dict(project="fastapi",threads=t,reduction=100*(1-m(ratios)),rss=mem,delta_kib=mem[1]-mem[0],rss_pct=100*(mem[1]/mem[0]-1),mad_pct=100*m(abs(x-m(ratios))for x in ratios),same=all(a[2:4]==warm[0][2:4]for pair in [warm,*rows]for a in pair),warm=warm,rows=rows)
  open(f'{k}-'+f,'w').write(json.dumps(d)+'\n')
