"""Worker utilization in native batches. CPU time is Linux user + system."""
import csv
import json
import statistics as st
import sys
m = st.median
w = csv.writer(sys.stdout)
w.writerow(["batch","project","threads","pairs","baseline_cores","candidate_cores",
            "paired_cpu_change_pct","paired_utilization_change_pct",
            "baseline_voluntary_cs","candidate_voluntary_cs","baseline_involuntary_cs",
            "candidate_involuntary_cs","AB_reduction_pct","BA_reduction_pct"])
for file in sys.argv[1:]:
    for case in map(json.loads,open(file)):
        rows=case["rows"]
        def cores(run):
            return run[4]/run[0]
        u,v = [m(cores(row[i]) for row in rows) for i in (0,1)]
        cpu = m(b[4]/a[4] for a,b in rows)
        util = m(cores(b)/cores(a) for a,b in rows)
        switches = [m(row[i][j] for row in rows) for j in (5,6) for i in (0,1)]
        changes = [100*(1-m(b[0]/a[0] for a,b in rows[i::2])) for i in (0,1)]
        w.writerow([file,case['project'],case['threads'],len(rows),
             *(round(x,4) for x in [u,v,100*(cpu-1),100*(util-1),*switches,*changes])])
