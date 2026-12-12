from collections import defaultdict
import csv,statistics as s,sys
d=defaultdict(list)
for line in csv.DictReader(open(sys.argv[1])):
    if int(line['pair']) < 0:
        continue
    k=(line['study'],line['project'],line['workers'],line['batch'])
    d[k].append((int(line['cand_ns'])/int(line['base_ns']),
                 int(line['base_KiB']),int(line['cand_KiB'])))
print("study,project,workers,batch,n,reduction_pct,MAD_pp,base_KiB,cand_KiB,delta_KiB,rss_pct")
for k,rows in sorted(d.items()):
    q,a,b=zip(*rows)
    m=s.median(q)
    x,y=s.median(a),s.median(b)
    vals=[100*(1-m),100*s.median(abs(v-m) for v in q),x,y,y-x,100*(y/x-1)]
    print(*k,len(rows),*(round(v,4) for v in vals),sep=',')
