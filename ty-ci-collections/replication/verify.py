import json
from statistics import median as med

d = json.load(open("timings.json"))
assert d["freeze"]["frozen"]["packages"] == d["freeze"]["tag"]["packages"]
assert d["sha256"]["firb"] == d["sha256"]["irisb"]
print("workload,batch,threads,pairs,main_s,patch_s,reduction_pct,mad_pp,rss_delta_kib,rss_delta_pct")
for workload in ("frozen", "repeat", "tag"):
    checks = {}
    for v in d[workload]["verify"]:
        x, y = v["validation"]
        assert x == y and x["count"] == 1044
        checks[v["threads"]] = (x["status"], x["stdout"])
    for i, group in enumerate(d[workload]["batches"], 1):
        for batch in group:
            t = batch["threads"]
            rows = batch["rows"]
            assert len(rows) >= 10
            for pair in [batch["warm"], *rows]:
                for run in pair:
                    assert tuple(run[2:4]) == checks[t]
            ratios = [b[0] / a[0] for a, b in rows]
            timing = [med(row[k][0] for row in rows)/1000 for k in (0, 1)]
            rss = [med(row[k][1] for row in rows) for k in (0, 1)]
            reduction = 100 * (1 - med(ratios))
            mad = 100 * med(abs(x - med(ratios)) for x in ratios)
            assert rss == batch["rss"] and reduction == batch["reduction"] and mad == batch["mad_pct"]
            result = (*timing, reduction, mad, rss[1] - rss[0], 100 * (rss[1] / rss[0] - 1))
            print(workload, i, t, len(rows), *(round(x, 4) for x in result), sep=",")
