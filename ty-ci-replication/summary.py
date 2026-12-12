import json,sys,statistics as st,pathlib
def load(n):
 return {(x["project"],x["threads"]):x for x in map(json.loads,open(n))}
for n in sys.argv[1:]:
 v=load(n+'.verify');d=[load(n+'.'+str(i)) for i in (1,2) if pathlib.Path(n+'.'+str(i)).exists()]
 for k,t in v:
  a=[j[k,t] for j in d if (k,t) in j]
  if not a:continue
  ok=v[k,t]['ok'] and all(j['same'] and j['warm'][0][2:4]==a[0]['warm'][0][2:4] for j in a)
  def pair(f):return '/'.join(f'{f(j):+.2f}' for j in a)
  def med(col,l):return pair(lambda j:st.median(row[l][col] for row in j['rows']))
  print(n,k,t,ok,min(j['reduction'] for j in a),len(a[0]['rows']),v[k,t]['validation'][0]['count'],pair(lambda j:j['reduction']),pair(lambda j:j['mad_pct']),pair(lambda j:j['delta_kib']),pair(lambda j:j['rss_pct']),med(0,0),med(0,1),med(5,0),med(5,1),med(1,0),med(1,1))
