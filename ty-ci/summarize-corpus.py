import csv, json, statistics, sys
m=statistics.median
w=csv.writer(sys.stdout)
w.writerow(("project","threads","pairs","valid","files","base_s","candidate_s","increase_pct",
            "base_kib","candidate_kib","diff_kib","diff_pct","sd_pp","mad_pp","batch"))
for path in sys.argv[1:]:
    for row in map(json.loads,open(path)):
        pairs=row["rows"]
        a,b=[m(x[i][1] for x in pairs) for i in (0,1)]
        times=[m(x[i][0] for x in pairs) for i in (0,1)]
        files=row["verify"][0][0] if row.get("verify") else ""
        r=[y[0]/x[0] for x,y in pairs]
        w.writerow([row["name"],row["threads"],len(pairs),row["same"],files,*times,
                    100*(row["ratio"]-1),a,b,b-a,100*(b/a-1),
                    100*statistics.pstdev(r),100*m(abs(x-m(r)) for x in r),path])
