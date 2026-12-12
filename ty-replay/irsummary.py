import sys,json
from collections import defaultdict
x=defaultdict(list)
for line in sys.stdin:
 n,b,i,val=line.split()
 x[b+' '+n].append(int(val))
print(json.dumps({k:[round(100*(1-b/a),3),round(100*(1-c/d),3)] for k,(a,b,c,d) in x.items()}))
