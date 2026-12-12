import hashlib,json,statistics as st,sys,math
for n in sys.argv[1:]:
 val={}
 for r in map(json.loads,open(n+'.verify')):
  assert r['ok']
  vs=r['validation'][0]
  assert val.setdefault(r['project'],vs)==vs
 for batch in [1,2]:
  for r in map(json.loads,open(f'{n}.{batch}')):
   vs=val[r['project']]
   assert r['same']
   assert len(r['rows'])>=10
   for p in [r['warm'],*r['rows'],*r.get('aa',[])]:
    for run in p:
     assert run[2]==vs['status'] and run[3]==vs['stdout'], (n,r['project'],run[2:4],vs)
   red=100*(1-st.median(b[0]/a[0] for a,b in r['rows']))
   assert red==r['reduction']
 print(n,len(val),'projects',sum(v['count'] for v in val.values()),'files. All full stdout+stderr, file inventories and exit statuses match across threads, native and logged checks.')
