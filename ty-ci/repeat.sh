#!/bin/bash
set -eu
cd /workspace/ov/proof
python3 summarize-corpus.py screen4 >screens.csv
targets=$(python3 -c 'import csv;print(" ".join(x["project"] for x in csv.DictReader(open("screens.csv")) if float(x["increase_pct"])>=5 or float(x["diff_pct"])>=1.5))')
if [ -n "$targets" ]; then
    VERIFY=0 taskset -c 1-4 python3 screen.py 10 $targets > repeat4
    python3 summarize-corpus.py repeat4 >repeats.csv
fi
