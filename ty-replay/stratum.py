"""Order and executable placement effects using medians. No grading."""
import statistics as s,json,sys,random,math
rng=random.Random(711)
for row in map(json.loads,sys.stdin):
 if row['t']!=4:continue
 pairs=row['pairs']
 def ratio(p):return 100*(1-p[1][0]/p[0][0])
 vals=[ratio(p) for p in pairs]
 blocks=[vals[i:i+32]for i in range(0,len(vals),32)]
 assert len(vals)==len(blocks)*32
 draws=sorted(s.median(z for b in rng.choices(blocks,k=len(blocks))for z in b) for _ in range(4000))
 print('batch',row['batch'],'95% interval, preserving crossover blocks',draws[100],draws[-101])
 for ab in (0,1):
  for replica in (0,1):
   xs=[z for i,z in enumerate(vals) if (i+row['batch']-1)%2==ab and (i//16+row['batch']-1)%2==replica]
   print(['AB','BA'][ab],'main loaded from slot',replica,'n',len(xs),round(s.median(xs),3))
