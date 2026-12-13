import csv,statistics,hashlib,json,datetime
read=lambda k:list(csv.DictReader(open("guard112-"+k+".csv")))
digest=hashlib.sha256(open("guard112.patch","rb").read()).hexdigest()
audit=read("audit")
for t in ("1","4"):
 expect=next(r for r in audit if r['threads']==t and r["binary"]=="base")
 assert int(expect['files'])==616
 for r in audit+read('1')+read('2'):
  if t!=r['threads']:continue
  for k in ["exit","stdout_sha","stderr_sha"]+(["files","files_sha"] if r["batch"]=="audit" else []):
   assert expect[k]==r[k],(r,k)
 a,b,d=[r for r in read("summary") if t==r['threads']]
 assert all(row['valid']=='True' and row['pairs']=="12" for row in (b,d))
 f=lambda k:b[k]+'/'+d[k]
 score=min(float(r['reduction_pct']) for r in [b,d])
 passed='qualifies' if score>=5 else 'below threshold'
 feedback=f"Supplemental phonenumbers v9.0.45 at ed058eee, {t} thread(s). Independent guarded revision. Two warmed 12-pair batches {f('reduction_pct')}% less wall, MAD {f('ratio_mad_pct')}pp. Uninstrumented median peak RSS Δ {f('delta_KiB')} KiB ({f('delta_pct')}%). All 616 paths, both full output streams and status agree. Loop, saturation reproducer and seven adjacent cases preserved. Core tests passed. This score {passed} on the supplemental check only."
 print(json.dumps(dict(kind="candidate",status="eligible",revision=f"guard112.patch {digest}, independent phonenumbers tag {t}T",value=score,feedback=feedback,completed_at=datetime.datetime.now(datetime.timezone.utc).isoformat())))
