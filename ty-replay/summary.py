import json,sys,statistics as s
med=s.median
print('name,t,batch,pairs,gain%,MADpp,AB%,BA%,Ams,Bms,AKiB,BKiB,deltaKiB,delta%,Aswitch,Bswitch,Acpu,Bcpu,steal%')
for row in map(json.loads,sys.stdin):
 pairs=row['pairs']
 x=[100*(1-b[0]/a[0]) for a,b in pairs]
 z=med(x)
 def stat(i,j):return med(p[i][j] for p in pairs)
 a,b=stat(0,1),stat(1,1)
 steal=[int(row[k][1].split()[8]) for k in ['start','end']]
 parity=row['batch']-1
 print(row['project'],row['t'],row['batch'],len(x),*(round(v,3) for v in [z,med(abs(y-z) for y in x),med(x[parity::2]),med(x[1-parity::2]),stat(0,0)/1e6,stat(1,0)/1e6,a,b,b-a,100*(b/a-1),stat(0,2),stat(1,2),stat(0,4),stat(1,4),(steal[1]-steal[0])/(row['end'][0]-row['start'][0])/5]),sep=',')
