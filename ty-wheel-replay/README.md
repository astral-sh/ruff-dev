# FastAPI and Wheel replay of ruff-dev #107

Independent ty-ci-v1 comparison on Linux x86-64 (Xeon Platinum 8573C), CPU affinity 0–3. Rust 1.98.0 release, LTO off for all arms. Only 2/53 projects were timed here. The draft links the full corpus audit. The archive contains the two pins, paths, deps, compiler, commands, raw pairs, uninstrumented RSS, correctness audit, code and counter calibration.

A is unmodified astral-sh/ruff main aa767877ceec82cce3b8359929443b0496303934. B is a byte-identical copy. R applies the single-file GitHub patch from #107 at 5e222cf9986591e0960f99d95ebcf075ea219dcb on A. Both schedules scored below 5% at one thread where the hint is inactive. FastAPI at four threads improved in both execution orders but missed the threshold. Wheel slowed in both orders. No suite claim.

## Four-thread paired reductions

|Project|Batches (%)|Score (%)|Same-binary negative control (%)|Ratio MAD (pp)|Median peak RSS change (KiB, %)|
|---|---:|---:|---:|---:|---:|
|FastAPI|2.77 / 1.57|1.57|−0.43 / −0.39|4.62 / 4.23|−478 (−0.46%) / −452 (−0.44%)|
|Wheel|−4.75 / −3.06|−4.75|0.14 / −0.57|4.64 / 3.70|+142 (+0.25%) / +140 (+0.24%)|

[All wall and peak RSS measurements by project, threads and batch](r.csv). The block-bootstrap 95% intervals for four-thread paired reductions are [1.23,3.78]% and [0.39,3.20]% on FastAPI, [−6.11,−2.94]% and [−4.11,−1.83]% on Wheel. Median voluntary switches on FastAPI dropped from 160 to 117 and 116.5. Estimated parallelism, CPU seconds divided by wall seconds, increased from 3.37 and 3.38 to 3.50 and 3.49. On Wheel it fell from 3.21 to 3.06 and 3.08. This is consistent with changing how well workers overlap. Guest CPU steal ranged from 0.48% to 1.43%. No other jobs in the guest during native timing.

## Wheel ordering experiment

The [scheduling model](priority.txt) puts Wheel size ranks 0, 2, 4, 3, 1 first in that order. The macOS support module uses plain `import ctypes`, which does not contribute to its named-import count. The checker schedules the 16,741-byte module fifth. We compared two byte-identical copies of a test binary with an environment switch to swap the fourth and fifth files at four threads. U leaves R ordering unchanged and V exchanges `macosx_libfile.py` and `wheelfile.py`. All other priorities are fixed. The switch only serves the experiment.

Compared to main at four threads, unchanged ordering U scored −3.29% (−3.29% / −3.12%) and V scored −2.39% (−0.97% / −2.39%). The direct V/U comparison improved 2.07% [0.29,3.04]% in batch one and 0.03% [−0.58,1.04]% in batch two. Restoring macosx_libfile.py to the first four workers did **not** eliminate the regression. The evidence for that particular exchange as a contributor is weak.

[Full ablation wall and memory measurements](u.csv). U and V each use A as the reference. The exploratory direct comparison matches V to U by round in random order. Intervals bootstrap eight-round blocks 10,000 times.

## Methods and reproduction

[Download the code and raw data](data.tgz) and unpack in a fresh directory. Start with clean clones of ruff at /workspace/ruff and Wheel and FastAPI under /workspace/proj. Check out the commits in freeze. Create local .venv environments using the CPython build in freeze, and install the listed packages, including local editable FastAPI. Use uv, Rust 1.98.0 and Python 3.11+. Save the bundled results elsewhere before running, since the scripts refuse to overwrite existing raw output.

```sh
bash build.sh
taskset -c 0-3 python cross.py r RB 24,96 fastapi wheel > r.log
taskset -c 0-3 python ab_cross.py u VU 24,96 wheel > u.log
python summarize.py r > r.csv
python summarize.py u > u.csv
python contrasts.py r
python ab_contrasts.py u
python bootstrap.py
bash verify.sh
python ir.py fastapi 4 AR
python ir.py wheel 4 AR
```

Each schedule passed 91 ty_project tests. The runner verifies SHAs, Python and dependencies, and compares sorted debug file lists (FastAPI 54, Wheel 15), exit status and SHA-256 hashes of complete stdout and stderr. It checks exit and both hashes after every native process. Comparisons rotate three binaries through stable inodes with hash verification and warmups every eight rounds. Every comparison runs two batches of 24 pairs at one thread and 96 pairs at four threads. Comparison order within rounds is randomized, baseline/candidate order alternates, and batch two reverses the starting order. Each raw JSON line includes both wall times in ns, wait4 peak RSS in KiB, CPU seconds and context switches for a fresh pair. All wall scores take the smaller paired median percentage reduction. Negative values indicate regressions. CSV reports order strata, median absolute deviations on the paired ratio in percentage points, absolute and relative peak changes, and maxima. Approximate 95% score intervals use 2,000 bootstrap samples of four-round blocks.

## Instructions only

Valgrind 3.24.0 Cachegrind at /workspace/vg, whole-process Ir, ABBA order, four threads. The calibration executable has exactly 200,004 instructions and Cachegrind reported 200,004. Valgrind changes concurrent scheduling. Its elapsed time and memory are excluded from every score and RSS estimate.
The paired instruction reductions were +0.347% and −0.159% (FastAPI) and −0.068% and −0.047% (Wheel). No instruction win.
