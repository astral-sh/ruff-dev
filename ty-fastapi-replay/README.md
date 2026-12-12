# Independent FastAPI scheduling check

**FastAPI db70c3c1, four threads, default release.** Starting importers of more bundled standard library modules earlier scored **5.49%** in two initial batches and **6.59%** in two larger confirmation batches. CPU utilization consistently increased, with median CPU/wall changing from 3.19–3.21 to 3.32–3.37 cores. Median voluntary context switches fell from 128–134 to 114.5–117. This is consistent with better overlap among workers. Cachegrind counted 0.11% and 0.33% more instructions. No suite or instruction win is claimed.

**The runner was noisy.** The four-thread self comparisons changed direction and one exceeded 5%. [Another independent study](https://github.com/astral-sh/ruff-dev/blob/8536135a245086ceefef3820cf913dc898a047ec/ty-replay/README.md) observed a smaller effect. The magnitude and qualification depend on the runner. [Draft #106](https://github.com/astral-sh/ruff-dev/pull/106) also changed parallelism, but its default four-thread result here fell below the threshold. Its instruction counts changed by less than 0.01%. Both scheduling policies are bypassed at one thread, so the one-thread rows are controls. In particular, the apparent initial one-thread gain for #106 and slowdown in the first bundled batch should be interpreted cautiously.

## Results

All rows are full `ty check --python .venv fastapi` processes, 54 files. Positive reduction means faster. Each row shows two separate batches. Memory is the difference between per-batch medians of native process peaks. Negative scores are regressions.

| Threads | Patch | Pairs per batch | Reduction, % | Score, % | MAD, points | Δpeak KiB | Δpeak % |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 4 | #106 | 96 | +3.76 / -3.35 | -3.35 | 13.68 / 20.15 | +1226 / +1236 | +1.195 / +1.204 |
| 4 | Baseline against itself | 24 | -5.81 / -2.63 | — | 19.80 / 19.98 | -154 / -6 | -0.150 / -0.006 |
| 4 | Bundled imports | 96 | +5.49 / +6.59 | +5.49 | 14.85 / 12.07 | +102 / -78 | +0.099 / -0.076 |
| 1 | #106 | 16 | +8.83 / +7.37 | +7.37 | 19.45 / 16.08 | +102 / -64 | +0.106 / -0.066 |
| 1 | Bundled imports | 16 | -20.53 / +0.90 | -20.53 | 23.40 / 13.78 | -88 / +46 | -0.091 / +0.048 |
| 4 | Baseline against itself | 96 | +6.51 / -2.22 | — | 16.79 / 21.61 | +126 / +94 | +0.123 / +0.092 |
| 4 | Bundled imports | 192 | +7.19 / +6.59 | +6.59 | 20.12 / 21.69 | +132 / +158 | +0.129 / +0.154 |
| 1 | #106 | 32 | +4.16 / +8.97 | +4.16 | 14.15 / 15.12 | +106 / +136 | +0.110 / +0.141 |
| 1 | Baseline against itself | 16 | -10.62 / +7.48 | — | 15.10 / 20.68 | +90 / -28 | +0.093 / -0.029 |
| 1 | Bundled imports | 32 | +9.93 / -1.81 | -1.81 | 19.46 / 20.57 | -50 / -122 | -0.052 / -0.126 |

Across all four batches, 576 bundled pairs and 240 self comparisons gave pooled median reductions of +6.76% and +0.18%. The exploratory difference was +6.58 percentage points with a 95% bootstrap interval from +1.52 to +11.32. Worker utilization improved by 0.119 cores relative to placebo (0.087 to 0.151). The results support a benefit here but cannot establish that it exceeds 5% generally. Order matters too. In the two larger batches, AB-only reductions were 9.11% and 4.31% and BA-only were 2.05% and 8.06%. Host steal averaged 1.71% and 2.43%. The larger one-thread test did not confirm the early 20.53% regression or the apparent control win for #106.

[Raw data, scripts, patches and environments](evidence.tar.xz) · [First study](result1.csv) · [Larger study](result3.csv) · [CPU utilization](capacity.csv) · [Placebo comparison](placebo.csv)

## Reproduction

Use Linux, Rust 1.98.0, CPython 3.12.14 and uv. The runner was an Intel Xeon Platinum 8573C virtual machine with five vCPUs and a four-CPU quota. Native checks were pinned to CPUs 0–3, with no competing work in the VM. The underlying host varied. No allocator changes. All variants used identical default release settings, including fat LTO. Baseline and #106 executables were reused from this same checkout and build configuration. Exact binary and patch hashes, compiler, project SHAs, CLI arguments and dependencies are in the archive.

Unpack the archive at /workspace/experiment. Create an empty /workspace/ty-env.sh if Rust is already in the PATH. Run on a fresh machine with an empty /workspace/proj. The manifest is from lolpack/type_coverage_py at b1f86865, blob 39eb3e6e.

```sh
git clone https://github.com/astral-sh/ruff /workspace/default
cd /workspace/default
git checkout --detach aa767877ceec82cce3b8359929443b0496303934
cargo +1.98.0 fetch --locked
cd /workspace/experiment
python replay.py
python freeze-check fastapi black httpcore
bash build base await bundled
taskset -c 0-3 python bench.py valid fastapi,black,httpcore await,bundled -1 -1 >valid3
bash run1
bash run3
python analyze.py raw1? >result1.csv
python decompose.py raw1? raw3? >capacity.csv
bash vgcheck
python ir.py fastapi 4 bundled >countsB
python ir.py fastapi 4 await >countsA
python audit.py
```

The last commands expect Debian Valgrind 3.24.0 extracted to /tmp/vg. Cachegrind counts instruction references across all four workers for the entire check with cache and branch simulation off. Static loops measured the expected 2,004 and 22,004 instructions. Comparison order is AB then BA. This changes the interleaving of workers. No instrumented wall or RSS results are used.

The 91 ty_project library tests passed for each patch. Run `CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 test --release --locked -p ty_project --lib` with each patch applied individually. LTO was disabled only for test builds. File sets, statuses and both entire diagnostic streams matched in native checks of FastAPI, Black and HTTPcore at both thread counts. FastAPI is the only workload timed here. This independent subset supplements the PR's corpus check.

## Reading the data

Each round launches fresh processes at the same symlink path. Each batch includes a debug verification and a native warmup per binary, excluded. A seeded shuffle interleaves paired variants, including A/A runs of the same baseline executable. Treatment order alternates. Even indices run baseline first except in raw32 and raw34, where odd indices do so. The later batches have a larger placebo sample. We did not discard any timing outliers.

Rows in raw* contain project, threads, variant, round index and observations in baseline-then-treatment order. Each observation contains elapsed milliseconds around Popen and wait4, native process peak RSS in KiB, CPU milliseconds, voluntary and involuntary switches, host steal ticks and total ticks from /proc/stat, then exit status and SHA256 of the complete stdout and stderr. Negative rounds contain one observation. Round −2 replaces the stderr hash with a hash of the sorted checked paths from debug logs. Round −1 contains the normal warmup.

The result CSVs report median paired reductions, absolute median deviations, AB and BA subgroups, descriptive 95% percentile intervals from 2,000 bootstrap resamples of consecutive ABBA or BAAB blocks, median and maximum process peak RSS and change of medians. Score is the smaller paired reduction across two batches. Intervals can be optimistic under longer correlations.

Capacity is an accounting identity. Split each wall difference into the CPU-time difference divided by thread count and the remaining difference, each scaled by baseline wall. The residual includes idleness, blocking, serial work and preemption. It cannot isolate Salsa waits. The capacity CSV reports medians and central-half means by wall-time rank.

As a sensitivity check, run `python placebo.py`. This pools the raw four-thread bundled and placebo pairs across all four batches and subtracts their independently calculated median reductions, in percentage points. Worker difference uses the change in CPU time divided by elapsed time, in cores, for each pair. Intervals use 4,000 percentile bootstrap replicates drawn in eight-round blocks within each batch, retaining local timing variation and pair order. Later batches account for a larger fraction of placebo pairs than treatment pairs. This exploratory comparison does not contribute to the score.

The [full corpus audit](https://github.com/astral-sh/ruff-dev/blob/86e54ca84bf326f4c8996bb3c8da85c0bae3464b/ty-bundled-review/README.md) includes project-level peak RSS, regressions and diagnostic comparisons. Separately from timing, I reproduced all four expected complete diagnostic hashes in the [Django file-order matrix](https://github.com/astral-sh/ruff-dev/blob/cda3e631f96f9861210037b7c78df6c035ef1da7/ty-affinity/matrix.py) with unmodified main, the pinned f608b240 environment and Rust 1.98 default release. See django_matrix.log. This shows an existing inference-order sensitivity on main. The bundled scheduling rule is bypassed for this 909-file project.
