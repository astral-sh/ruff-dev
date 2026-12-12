# Independent replication of ruff-dev #104

The module-binding scheduler reproduced a project-specific **6.19%** wall-time score on aiohttp at four threads. Black at four threads missed 5% on this runner. The serial path bypasses this optimization.

Each cell shows batch 1 / batch 2. Positive reductions indicate faster checks. The score is the smaller reduction. RSS changes compare the median peak across native candidate checks with that of main. MAD is the median absolute deviation of paired ratios in percentage points.

| Project | Threads | Reduction % | MAD | Δ peak KiB | Δ peak % |
|---|---:|---:|---:|---:|---:|
|aiohttp|4|10.15 / 6.19|10.76 / 11.39|452 / 438|0.41 / 0.39|
|aiohttp|1|−0.78 / −2.55|6.99 / 6.12|258 / 52|0.25 / 0.05|
|Black|4|4.47 / 10.45|13.29 / 13.83|542 / 716|0.51 / 0.67|
|Black|1|5.77 / −0.93|6.24 / 18.23|94 / 68|0.09 / 0.07|

## Uncertainty

The same-main four-thread controls yielded apparent reductions of 2.62% / 4.57% on aiohttp and 8.27% / 4.47% on Black. The 95% descriptive block intervals for aiohttp's comparison span 3.96% to 12.15% and −2.29% to 9.51%. On aiohttp, utilization (process CPU time divided by four times wall time) increased by 3.27 / 3.67 percentage points and voluntary context switches fell by 33.5 / 32 (median paired differences). Context switches also fell on Black. These observations are consistent with less blocking but cannot identify its cause. See host-results for comparisons and identical-main controls, including estimated CPU steal and throttling. Use caution extrapolating to another runner.

The order of the two CLI invocations also matters. On Black, the four-thread comparisons with main first gave 0.33% / 3.94%, versus 9.62% / 17.20% with the candidate first. On aiohttp the corresponding results were 8.71% / 3.72% and 10.15% / 8.87%. See order.py for this exploratory split. The score uses all pairs with balanced order.

## Reproduce

Linux 6.18.57 x86-64, Xeon Platinum 8573C, five guest CPUs, four CPU quota. No concurrent setup, builds or profiling during timing. No allocator changes. Both binaries used the same Rust 1.98.0 release profile with LTO disabled. compiler and hashes identify the compiler and artifacts. d.patch is the diff of ruff-dev #104 at a6ea6dbab15c9faa6b264c92570307c96b92d0ac. Install uv 0.12.19 and CPython 3.12.14. Copy this directory to /tmp/pop on a fresh runner. manifest contains paths and repositories extracted from [the pinned manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). freeze records exact project revisions, check commands, Python and dependencies. This replication covers two of 53 projects. d-omitted lists the 51 other workloads.

```sh
cd /tmp/pop
python3.12 replay.py
git clone https://github.com/astral-sh/ruff /workspace/ruff
cd /workspace/ruff
git checkout aa767877ceec82cce3b8359929443b0496303934
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty /tmp/pop/base
git apply /tmp/pop/d.patch
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty /tmp/pop/d
cargo +1.98.0 test --release --locked -p ty_project --lib
cd /tmp/pop
bash runstats d 64 black aiohttp
python audit.py d
python summary.py d
python controls.py
python host.py
```

94 project library tests passed. Both thread counts checked the same 52 aiohttp and 43 Black files with matching exit and full diagnostics. No exceptions. d.verify records the count and hash of sorted debug-logged paths, exit and full stdout hash. Every native run matched this hash including stderr.

## Data

d.1 and d.2 are JSONL. Each fresh process records elapsed ms, wait4 peak KiB, exit status, SHA256 of stdout and stderr together, user plus system ms, voluntary and involuntary switches, total vCPU ticks, stolen ticks and throttled microseconds. Readings from /proc/stat and cgroup cpu.stat surround the timed interval and include all processes. They are aggregate counters.

After separate warmups each project and thread count uses baseline/candidate pairs alternating order, 12 pairs at one thread and 64 at four. At four threads the driver inserts two alternating same-main control pairs after every four comparison pairs. The first value in the stored pair is always the baseline regardless of execution order. host.py resamples four adjacent pairs as blocks 4096 times. No adjustment or exclusions.

Columns in summary are artifact, project, threads, matched, wall score, pairs per batch, file count, paired reduction %, MAD in percentage points, peak RSS changes in KiB and %, median elapsed ms for base then candidate, median voluntary switches for base then candidate, median peak KiB for base then candidate.

## Instructions

Extract Debian Valgrind 3.24.0 into /tmp/vg. Each full CLI check compares its diagnostics and status with the native warmup. ABBA pairs count Cachegrind Ir across all four threads with cache and branch simulation disabled. Valgrind serializes execution. The instruction results are independent of the wall-time score.

```sh
gcc -static -nostdlib cal.S -o /tmp/cal
bash vg /tmp/cal
grep summary cache
python ir.py d black aiohttp
```

The reference loop yielded the expected 200004 instructions. d.ir records project, binary, instructions, exit and combined diagnostic hash.

On aiohttp, instructions increased by 0.004% / 0.091%. On Black they increased by 0.146% and decreased by 0.008%. Run `python irscore.py d` to calculate reductions. Neither project qualifies on instructions.
