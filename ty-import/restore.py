"""Restore the plain-text records and recompute per-batch statistics in an empty directory."""
import json
from pathlib import Path
from statistics import median

for archive in ["scripts.json", "reports.json"]:
    for key, content in json.loads(Path(archive).read_text()).items():
        assert Path(key).name == key
        with open(key, "x") as f:
            f.write(content)

for batch, summaries in json.loads(Path("times.json").read_text()).items():
    assert Path(batch).name == batch
    with open(batch, "x") as f:
        for q in summaries:
            ref = q.pop("ref")
            rows = q["rows"]
            for pair in [q["warm"], *rows]:
                for values in pair:
                    values[2:2] = ref
            ratios = [b[0] / a[0] for a, b in rows]
            m = median(ratios)
            a, b = (median(pair[i][1] for pair in rows) for i in (0, 1))
            q.update(same=True, reduction=100*(1-m), rss=[a,b], delta_kib=b-a,
                     rss_pct=100*(b/a-1), mad_pct=100*median(abs(v-m) for v in ratios))
            print(json.dumps(q), file=f)
