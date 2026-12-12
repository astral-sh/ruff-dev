# Named imports from bundled stubs

[Reports](reports.json), [scripts](scripts.json) and [timings](times.json) contain the raw timings, compiler version, source diff, test totals, calibration, verified checks and replay scripts for the author's ty-ci-v1 FastAPI study.

## Reproduction

Use Linux, CPython 3.12.14, uv, rustc 1.100.0 and the workspace at /workspace. The original VM had an Intel Xeon Platinum 8573C, five virtual CPUs and a four-CPU quota. No simultaneous build or counting job ran during the measurements. Some host noise remains. The separate corpus review also measures per-project regressions and memory.

1. Download the three JSON files and restore.py to an empty directory at /workspace. Run `python restore.py`. Every process had the same status and full diagnostic digests in its batch. These are stored once per batch as `ref`. Other process fields are numeric. Clone astral-sh/ruff to /workspace/ruff and check out aa767877ceec82cce3b8359929443b0496303934. The two builds use the same locked release profile with LTO disabled. The original baseline was already present and matched an independently rebuilt copy. See bsha, stdcompiler and closeBuildBase.
2. Clone the Python projects in stdfreeze to /workspace/proj/NAME, check out each recorded SHA and install the exact packages in a .venv for each, e.g. via the included replay.py. Copy stdfreeze to /tmp/freeze and download the [pinned manifest](https://raw.githubusercontent.com/lolpack/type_coverage_py/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json) to /tmp/manifest before invoking it. The manifest is JSON-equal to lolpack/type_coverage_py at b1f86865f4730d34c867f4b7447dd355b00ac710. This local panel checks 333 files on eight projects and times FastAPI. stdmissing lists the other 45 projects.
3. Run the following sequentially. Set the Rust and Cargo paths in ty-env.sh for the local machine. Place Valgrind 3.24.0 under /workspace/vg or adjust its paths in both instruction scripts.

```sh
bash build base
cp base closeBase
git -C ruff apply ../bundled.diff
bash build bundled
gcc -nostdlib -static cal.S -o cal
VALGRIND_LIB=/workspace/vg/usr/libexec/valgrind vg/usr/bin/valgrind --tool=cachegrind --branch-sim=no --cache-sim=no ./cal
bash brun
bash serialbundled
```

## Interpreting the files

bf0 and bf1 have 180 four-worker pairs and 16 serial pairs each. bs0 and bs1 have 96 supplementary serial pairs each. Fresh native processes run via a common executable name, with one warmup of each arm. Pairs alternate baseline-first and candidate-first. The next batch starts in the opposite order. Working directory is the project root, TY_MAX_PARALLELISM and RAYON_NUM_THREADS both set to the worker count. The command is `ty check --python .venv fastapi`.

Each raw pair is stored in baseline, candidate order with elapsed ms, peak KiB from wait4, status, full stdout/stderr SHA256, CPU ms, voluntary and involuntary context switches, and /proc/stat steal ticks. bverify compares sorted checked-file lists separately via debug logs. bftable and bstable have median paired time reductions, ratio MAD, absolute and relative peak changes and marginal medians. bfci and bsci report reductions, nominal 95% intervals using 2,000 adjacent-pair block resamples, and point estimates for both orders, for wall, CPU, wall/CPU and voluntary switches. bfir and bsir have whole-process instruction counts with Cachegrind in ABBA order, plus the full output comparison. A static calibration loop reports exactly 2,000,004 instructions. Instrumented timings and memory are excluded.


## Default release

Start at the patched checkout from the reproduction steps above. Run `bash bfatbuild` to build both arms with Cargo's default fat LTO, then `bash bfatrun`. The script restores the patch. `bt0` and `bt1` contain 224 parallel and 48 serial pairs per batch. The other fields and validation match the LTO-off study. Run `python bfatir.py fatcandidate fastapi >btir` separately for the whole-check instruction counts. `python bnoise.py bf0 bf1 bt0 bt1` computes average steal percentages using this VM’s five virtual CPUs and 100 Hz clock ticks. The CLI tests use `cargo test -p ty --release --locked` with LTO off.

## Executable placement control

After both benchmarks, run `bash bcrossrun`. This compares both independently built release pairs, 256 pairs twice each. It launches each arm through the same symlink and exchanges the contents of two fixed inodes every 16 pairs. It runs two warmups per arm after each change. The second batch reverses both the order of the builds and which arm gets the first inode. No changes to either executable or inference settings. The script reports all pairs. `bcstat` uses the same block intervals as above. This checks sensitivity to fixed file placement. It cannot account for every source of timing noise. The reference, candidate and thread counts match the original measurements.

`python bcgroups.py bc.*` reports both execution orders, both inode assignments and 95% intervals by resampling 32-pair blocks, each with 16 pairs per inode. There are only eight such blocks in a batch. `bash bpanel` screens the other seven local projects with 12 default-release pairs per batch. Inspect pnltable for per-project RSS changes, both positive and negative wall-time results and dispersion. This small panel is exploratory due to high VM variability.

## Secondary Black follow-up

The Black 6afc958 12-pair screen at four threads improved by 13.27% and 11.42%. Two 144-pair batches on the same default release binaries gave the summaries below. A runner disconnect left no raw logs for that follow-up. This excludes it from performance claims. To repeat it run `TS=4 BA=0 python bfatbench.py 144 fatcandidate black` and repeat with BA=1. Analyze with stdsummary.py and stdci.py.

| Batch | Reduction | MAD | 95% block interval | Median peak Δ | Switches | Instruction reduction |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| 1 | 5.191% | 20.15 pp | 1.29 to 11.29% | −208 KiB (−0.195%) | 159 to 145.5 | 0.0288% |
| 2 | 5.938% | 15.51 pp | −1.11 to 8.82% | −198 KiB (−0.186%) | 159 to 143.5 | 0.0009% |
