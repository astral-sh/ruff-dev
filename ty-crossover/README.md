# FastAPI independent replay on Rust 1.100.1

The standalone bundled-import patch scored **0.66% faster on FastAPI with four threads** and **6.60% slower with one thread**. This replay **missed the 5% threshold**. The four-thread result is sensitive to which binary runs first. Both 95% bootstrap intervals span zero, and CPU steal was high on the host despite no competing local jobs.

|Threads|Batch|Pairs|Median paired reduction|Ratio MAD (pp)|Median peak RSS Δ|Maximum peak RSS Δ|
|---:|---:|---:|---:|---:|---:|---:|
|1|1|16|−4.97%|16.05|+56 KiB (+0.06%)|+140 KiB (+0.15%)|
|1|2|16|−6.60%|22.20|+110 KiB (+0.11%)|+108 KiB (+0.11%)|
|4|1|224|+6.03%|21.47|−172 KiB (−0.17%)|−1,004 KiB (−0.96%)|
|4|2|224|+0.66%|20.56|+44 KiB (+0.04%)|−664 KiB (−0.63%)|

Baseline-first pairs gave −2.16 / −2.46% at four threads. Candidate-first pairs gave +8.21 / +3.50%. Median CPU time divided by elapsed increased from 3.20 to 3.32 and 3.17 to 3.33. Median voluntary switches fell from 176 to 137 and 175 to 140.5. This supports more overlap. The serial path bypasses the change and its slowdown is unexplained. Full-process Cachegrind 3.24 instruction reductions at four threads were +0.496 / −0.070%.

The patch only permutes the initial parallel work queue. It preserves the largest file, skips loading notebooks and caps its heuristic at 128 lines or 16 KiB per file. Textual imports can be spurious or unresolved. The solver and allocator are unchanged. All 54 files, exit code 1 and 15 full diagnostics matched in both thread configurations. Test logs show 90 tests passing on main and 91 on the patch. This replay covers 1/53 workloads. [Untested projects](bu.missing) · [Separate corpus audit](https://github.com/astral-sh/ruff-dev/blob/86e54ca84bf326f4c8996bb3c8da85c0bae3464b/ty-bundled-review/README.md)

## Reproduce

Clone astral-sh/ruff at aa767877ceec82cce3b8359929443b0496303934 in /workspace/ruff. Put these files in /workspace/replaybr. Use a fresh disposable runner with writable /tmp and CPUs 0–3. Install the [compiler](host) with rustup and cache the locked dependencies for offline builds. Match the [FastAPI revision, CPython and installed packages](freeze) in /workspace/proj/fastapi and its .venv. Use uv to install the listed dependencies, including the editable checkout. Copy the [pinned manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json) to /tmp/manifest. Install Valgrind under /tmp/vg/usr or edit its two paths in ir.py. Run in /workspace with the compiler on PATH.

```sh
touch ty-env.sh
unset CARGO_INCREMENTAL
bash replaybr/build br
git -C ruff apply ../replaybr/bu.diff
bash replaybr/build bu
git -C ruff apply -R ../replaybr/bu.diff
bash replaybr/do bu 224 fastapi
python replaybr/ir.py bu fastapi >replaybr/bu.counts
(cd replaybr && python report.py bu >bu.summary)
```

Both binaries use locked release with LTO off. [Raw batch 1](bu.1) · [Batch 2](bu.2) · [Results](bu.csv) · [Binary hashes](sums) · [File and diagnostic comparisons](bu.verify)

Each measured pair lists baseline then candidate with wall ms, peak RSS KiB, status, SHA256 of combined unfiltered output, CPU ms, voluntary and involuntary switches. Even rows launch baseline first, odd rows launch candidate first. Swap executable contents between two fixed inodes every 16 pairs, reverse initial placement between batches and use the same hard link for each fresh process. Warm both programs after every swap. Copying, warming and hashing are outside the timer. Linux wait4 supplies RSS and CPU from uninstrumented CLI runs. Score the lesser reduction across batches. Report all rows and use circular blocks of 8 for 2,000 bootstrap samples. Separately verify the instruction counter with two exact loops and submit four concurrent processes in ABBA order for counts only.
