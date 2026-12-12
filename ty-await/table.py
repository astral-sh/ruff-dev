"""Summarize the paired CLI batches. Durations in milliseconds, peak RSS in KiB."""
import csv,json,random,statistics as st,sys
w=csv.writer(sys.stdout)
w.writerow(["batch","project","threads","pairs","baseline_ms","candidate_ms","reduction_pct","paired_ratio_mad_pct","ci_low_pct","ci_high_pct","baseline_peak","candidate_peak","delta_peak","delta_peak_pct","baseline_voluntary_cs","candidate_voluntary_cs","equal"])
for f in sys.argv[1:]:
 for r in map(json.loads,open(f)):
  random.seed(0)
  rows=r["rows"]
  ratios=[b[0]/a[0] for a,b in rows]
  blocks=list(zip(ratios[::2],ratios[1::2]))
  ci=sorted(100*(1-st.median(x for pair in random.choices(blocks,k=len(blocks))for x in pair)) for i in range(2000))
  def med(col,k):return st.median(row[col][k] for row in rows)
  w.writerow([f,r["project"],r["threads"],len(rows),med(0,0),med(1,0),r['reduction'],r['mad_pct'],ci[50],ci[1949],*r['rss'],r['delta_kib'],r['rss_pct'],med(0,5),med(1,5),r['same']])
