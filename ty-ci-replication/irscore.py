import sys,collections
for n in sys.argv[1:]:
 d=collections.defaultdict(list)
 for row in open(n+'.ir'):
  name,label,ir,*rest=row.split()
  d[name].append((label,int(ir)))
 for name,rows in d.items():
  if len(rows)!=4:continue
  assert [r[0] for r in rows]==['base',n,n,'base']
  a,b,c,e=[r[1] for r in rows]
  print(name,*(round(100*x,3) for x in (1-b/a,1-c/e)))
