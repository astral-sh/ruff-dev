"""Recompute times (seconds) and variability (percentage points) from the raw pairs."""
import csv, json, statistics, sys
median = statistics.median
w = csv.writer(sys.stdout)
w.writerow(("batch", "workload", "threads", "base_s", "new_s", "reduction_pct",
            "sd_pp", "mad_pp", "min_reduction_pct", "max_reduction_pct",
            "base_kib", "new_kib", "diff_kib", "diff_rss_pct"))
for path in sys.argv[1:]:
    independent = path.startswith(("ind/", "mrpeer6/"))
    if independent:
        data = json.load(open(path))
        assert data["same"] and data["threads"] == 4
        rows = data["rows"]
        assert all(x[2:4] == data["warm"][0][2:4] for row in rows for x in row)
        summary, t = data, 4
    else:
        data = list(map(json.loads, open(path)))
        rows = [x[2:] for x in data if x[0] == "pair"]
        assert data[-1][0] == "summary"
        summary, t = data[-1][1], data[0][1]
    assert len(rows) == 10
    base, new = zip(*rows)
    ratios = [y[0]/x[0] for x,y in rows]
    reduction = 100*(1-median(ratios))
    assert abs(reduction-summary["reduction"]) < 1e-7
    times = [median(x[0] for x in arm)/(1000 if independent else 1) for arm in (base,new)]
    a,b = [median(x[1] for x in arm) for arm in (base,new)]
    w.writerow([path,"NumPy 2.5.5" if path.startswith("stable") else "NumPy frozen",t,
                *times,reduction,100*statistics.pstdev(ratios),
                100*median(abs(r-median(ratios)) for r in ratios),
                100*(1-max(ratios)),100*(1-min(ratios)),a,b,b-a,100*(b/a-1)])
