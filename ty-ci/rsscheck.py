import json,os,subprocess,sys,time
from pathlib import Path
seen=set()
while True:
 rows=list(map(json.loads,open("focus.mem")))
 for row in rows:
  p=row["project"]
  if p not in seen and abs(row["rss_pct"])>=1.5:
   seen.add(p)
   cmd="bench.py" if (Path('/workspace/proj')/p).exists() else "xbench.py"
   subprocess.run([sys.executable,cmd,"5","focus",p],check=True)
 if len(rows)==104:break
 time.sleep(10)
