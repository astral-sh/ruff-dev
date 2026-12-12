import json,statistics as s
for batch in [1,2]:
 for r in map(json.loads,open(f'd.{batch}')):
  if r['threads']!=4:continue
  for key in ['rows','aa']:
   z=[100*(1-b[0]/a[0]) for a,b in r[key]]
   print(batch,r['project'],key,'AB/BA',*[round(s.median(z[i::2]),2) for i in [0,1]])
