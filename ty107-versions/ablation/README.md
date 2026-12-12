# Scheduling sensitivity control

Run bash ablation/build.sh after the main study. It temporarily replaces the O patch with an experimental build using the exact schedule in #107, in which only the count returned for telemetry/_api.py varies. Arm A uses six (the real value on 0.160.0). Arm B uses seven (the real value on 0.167.0, where an extra import of find_spec from importlib.util counts). That breaks a three-way tie, moving the module from fifth to third in both versions. The Python files are untouched. The Bash script restores the O patch. Two 96-pair batches per version at four threads use a single executable and inode across both arms. Order alternates. Status and diagnostic hashes are checked throughout. This experimental build is neither a submitted optimization nor a ty-ci-v1 comparison with main. The check isolates one rank difference from all other source changes across revisions. It cannot isolate which competing jobs caused a timing difference.

See summary for per-batch native RSS and MAD. Running python analysis.py inside this directory produces 95% percentile bootstrap intervals (10,000 resamples of adjacent two-pair blocks) and checks against unmodified main's audit records.

|Tag|Reduction at 7 vs 6 (%)|95% intervals (%)|Ratio MAD (pp)|Peak change KiB (%)|
|---|---|---|---|---|
|0.160.0|2.071 / 2.088|[0.51, 3.09] / [1.25, 2.86]|5.05 / 3.10|+34 (+0.034) / +142 (+0.142)|
|0.167.0|1.389 / 2.515|[0.13, 2.74] / [1.68, 3.52]|4.07 / 2.24|+170 (+0.166) / +128 (+0.125)|

All outputs match the paired main release checks. Raising this count moves the cost of checking the whole module earlier. Small header changes can matter even with little change to the number of voluntary switches. This is a partial explanation of the difference between release tags. The numbers do not establish that resolving the single added import has a large cost, or explain which query is responsible.
