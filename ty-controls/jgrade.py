from statistics import median
import json,csv,sys,collections
prefix=sys.argv[1]; data=list(csv.DictReader(open(prefix+'.csv'))); raw=list(map(json.loads,open(prefix+'.raw')))
for n in sorted(set(a['name'] for a in data)):
 audits=[r for r in map(json.loads,open(prefix.split('.')[0]+'.audit')) if r[0]==n]
 assert all(r[-1] for r in audits)
 status,strout=audits[0][4:6]
 paths=audits[0][3]
 ir={}
 if not prefix.endswith('.aa'):
  for l in open(prefix+'.ir'):
   pr,i,ex,ctr,s,out,err=l.split()
   if pr==n:
    assert (status,strout)==(int(s),out)
    ir[int(i),ex!='base']=int(ctr)
 for t in [1,4]:
  a=[r for r in data if r['name']==n and int(r['workers'])==t]
  assert len(a)==2 and int(a[0]['pairs'])>=10
  sub=[d for d in raw if d['base']['project']==n and d['base']['threads']==t]
  assert all((e['out'],e['status'])==(strout,status) for d in sub for e in d.values())
  assert len(set(e['err'] for d in sub for e in d.values()))==1
  if ir: assert err==sub[0]['base']['err']
  if ir: assert all(l.split()[-1]==err for l in open(prefix+".ir") if l.split()[0]==n)
  def desc(k):return '/'.join(str(round(float(i[k]),3)) for i in a)
  switches=[]
  for batch in [0,1]:
   switches.append('→'.join(str(median(d[exe]['nvcsw'] for d in sub if d['base']['batch']==batch and d['base']['pair']>=0)) for exe in ['base',next(k for k in sub[0] if k!='base')]))
  notes=f"{n} {t}T wall time, 2 x {a[0]['pairs']} AB/BA pairs reduction {desc('reduction_pct')}%, MAD {desc('MAD_pp')}pp. Uninstrumented peak delta {desc('delta_KiB')} KiB ({desc('delta_pct')}%). Voluntary context switches {'/'.join(switches)}. All {len(paths)} checked paths, exits and diagnostics match."
  if ir and t==4: notes+=' Whole-process Cachegrind 3.24 ABBA 4T Ir reductions '+('/'.join(str(round(100*(1-ir[i,True]/ir[i,False]),3)) for i in [0,1]))+'%.'
  print(json.dumps([n,t,round(min(float(i['reduction_pct']) for i in a),6),notes],ensure_ascii=False))
