# Indexing conflicts between constraint assignments

These files reproduce full checks of [Ruff 91da9ce](https://github.com/astral-sh/ruff/tree/91da9cefa4ea5c9582a03ee75846139db9425e34) and the same revision with [the conflict index](https://github.com/astral-sh/ruff-dev/commit/d4091e7e6f68f68b3da9d92601e674cf1450a01f). No instrumentation or benchmark harness is part of the implementation.

## Inputs

The [manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json) selects 53 projects with install enabled or dependencies. The [earlier frozen corpus](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md) provides the same Git revisions, paths and Python environments. The original archive had SHA256 9259136cca2134cae54735e25086ebd3f8f51011d7378d79f0c5d6fb8315b2e1. Here `actual` and `xactual2` record the 11 projects under /workspace/proj and 42 under /workspace/extra. `freeze` is their concatenation sorted by name. Each row includes the full command, version and dependencies from the actual environment. Only editable checkout paths changed. `rel.freeze` is a separate NumPy 2.5.5 check sharing the benchmark NumPy venv.

Use Linux, CPython 3.12.14, uv, Rust 1.98.0 and GCC. Put this directory's contents in /tmp in an otherwise clean workspace. `compiler` gives the actual compiler, CPU, core budget and executable hashes. The original runner sourced /workspace/ty-env.sh and supplied `--config ~/.cargo/config.toml` to Cargo to use its configured package mirror.

```sh
git clone https://github.com/astral-sh/ruff /workspace/ruff
cd /workspace/ruff
git checkout 91da9cefa4ea5c9582a03ee75846139db9425e34
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.98.0 build --locked -p ty --release
cp target/release/ty /tmp/base
git fetch https://github.com/astral-sh/ruff-dev d4091e7e6f68f68b3da9d92601e674cf1450a01f
git checkout FETCH_HEAD
cargo +1.98.0 build --locked -p ty --release
cp target/release/ty /tmp/focus
export CARGO_PROFILE_DEV_DEBUG=0
cargo +1.98.0 test --locked -p ty_python_semantic --lib --test mdtest
cargo +1.98.0 clippy --locked -p ty_python_semantic --lib --tests -- -D warnings

cd /tmp
python replay.py $(python -c 'import json;print(*(r["name"] for r in map(json.loads,open("actual"))))')
python xreplay.py $(cat extra-names)
git clone --depth=1 --branch v2.5.5 https://github.com/numpy/numpy /workspace/released/numpy
ln -s /workspace/proj/numpy/.venv /workspace/released/numpy/.venv
python bench.py verify focus $(ls /workspace/proj) >focus.valid
python xbench.py verify focus $(ls /workspace/extra) >focus.xvalid
python rel.py verify focus numpy >focus.rvalid
python memory.py focus >focus.mem
```

The validation logs compare sorted debug-reported checking paths, exit codes and complete standard output. The native comparisons hash combined standard output and standard error. `focus.mem` gives elapsed ms, peak RSS in KiB, status and output SHA256 without instrumentation. Other than NumPy, these single native pairs may overlap other checks. Use them for RSS and output only.

## Instructions

```sh
cd /tmp
bash setup_dr
bash drone base numpy 3 numpy
bash drone focus numpy 1 numpy
bash drone focus numpy 2 numpy
bash drone base numpy 4 numpy
```

`setup_dr` verifies the SHA256 of DynamoRIO 11.92.20798. The client adds the number of original application instructions in each executed basic block to a thread-local counter, then sums all threads. It measures user-space instructions only. Static calibration loops return exactly 2,000,004 and 4,000,004. Four workers add about 8,000,000 instructions when each runs a million more two-instruction iterations. Both thread controls for the full checks are 1. Counter processes can overlap and their elapsed time and memory are excluded. Each .result file contains the executable label, exit status, stdout hash and instruction count.

## Native wall time and memory

```sh
for t in 4 1
do
    for i in 1 2
    do
        THREADS=$t python onebench.py 10 focus numpy >focus.$t.$i
    done
done
python rel.py 2 focus numpy >focus.released
python report.py wall
python report.py rss
python report.py verify
```

Fresh CLI processes use both TY_MAX_PARALLELISM and RAYON_NUM_THREADS set to the thread count. One warmup of each build precedes each alternating paired batch. Raw rows record elapsed ms, Linux wait4 peak RSS in KiB, exit code, SHA256 of combined output, CPU ms and voluntary/involuntary context switches. In each pair the baseline measurement is printed first regardless of launch order. The wall reduction is one minus the median candidate/baseline ratio. Variability is the median absolute deviation of paired ratios in percentage points. The wall score is the smaller reduction across batches. NumPy memory is the median peak in measured pairs. There is no suite wall-time score.

## Additional checks

- If the initial uninstrumented RSS change on a project had a magnitude of at least 1.5%, `python rsscheck.py >focus.recheck` measured five additional pairs at both thread counts. The RSS summary uses the medians of those fresh pairs, excluding warmups. Those runs may overlap correctness checks and have no wall-time score.
- In the Django memory pair, two four-thread errors in `django/db/models/fields/related_lookups.py` (lines 75 and 84) differed in the printed mixture of `Unknown` and `Divergent`. Run `python django-repeat.py` after the native comparison to test for the same variation on unchanged main. Both binaries produced the same four complete output variants in 17 runs at four threads. There are two independent variations, in those two messages and in `django/db/models/sql/query.py`. All one-thread checks agree. See `django-repeat` for raw hashes and `django.diff` for the original mismatch. No diagnostics are filtered.
- Run `bash stress.sh` from /tmp to repeat an independent differential check of inferred types through invariant, contravariant, gradual and recursive arguments. Both builds match on 902 reveals and 948 errors at both thread counts. See `stress.txt`.
- For a separate baseline probe, from the unmodified pinned Ruff checkout run `python /tmp/probe.py`, rebuild and run NumPy with one thread. `ncount` reports cumulative samples every 100,000 pair queries in path discovery. Columns are total, empty, multi-rule/grouped, sole impossibility, sole unary implication, sole binary implication, other singleton and unused. Counts include Salsa hits. This identifies the opportunity and does not participate in timing, memory or instruction comparisons.
- `independent.json` records a separate rebuild and paired counts on the frozen and released NumPy revisions. Its checkout root differs. Replacing /tmp/numpy with /workspace/proj/numpy in printed import search paths gives the primary run's exact frozen stdout hash. Baseline and candidate outputs agree without substitution on each runner.
- On Wheel the five-pair median reached +2.01% at four threads. An additional 60 pairs (`python bench.py 60 focus wheel >focus.wheel`) gave +392 KiB (+0.75%) at one and +462 KiB (+0.81%) at four. These medians take precedence over the five-pair and single-pair estimates. All samples remain available.
- `independent-lto.json` gives a second independent build with Rust 1.98.0's default release profile. Repeat the above after unsetting CARGO_PROFILE_RELEASE_LTO. The frozen check took 5.599% and 5.596% fewer instructions at one thread.
- `independent-rc.json` uses NumPy 2.6.0rc1 (590ea44bf1bbcf761cdb8e66865a7e118d87cbde) in the same environment as the frozen check, with LTO off. Coverage is 709 files and 7,813 diagnostics. This supplemental check saved 6.045% in both one-thread counts. Use the exact same check command after checking out this release candidate. The counts and spot RSS arrays give baseline, patched, difference and percent difference.
- `release-wall.json` gives two 10-pair independent wall batches on stable NumPy 2.5.5. The one-thread score is −1.05% (−1.05/+2.89%, MAD 1.70/2.55 pp). Four threads scored −1.63% (−1.63/−0.29%, MAD 3.88/4.37 pp). The one-thread instruction savings on that version are only 1.37%. The two-pair local release check in `focus.released` is for verification only.
- `independent-wheel.json` records 60 additional RSS pairs per thread count on Wheel from a second runner. Medians of paired changes were +158 KiB (+0.30%) and +168 KiB (+0.29%) at one and four threads.
- `python django-order.py` reproduces both outputs of the original Django mismatch at **one thread**, on either build. The commands all check the same 909 files. Prefixing already-included paths in the full-package command changes the first lookup of a cyclic model type. With each prefix fixed the two binaries agree. See `django-order.txt`.
- For a separate probe of work actually removed, run `python /tmp/probefocus.py` in the patched checkout, rebuild and run the one-thread NumPy check. The three columns in `fcount` report conflict inserts served by the arena cache, inserts classified by the ordinary query, and larger-ID fallbacks respectively. The probe reports every 10,000 conflicts. No probe is enabled in the scored binaries.
- I also ran the Django order script with the root changed to /workspace/proj/django (`django-original-root.txt`). Prefixing `lookups.py` reproduces the difference on either build. A separate runner got four distinct hashes using these prefixes. Locally the prefixes gave two on each root, covering the original paired difference. The parallel repeats on both builds gave all four.
- At four threads, independent calibrated DynamoRIO counts on frozen NumPy were 317,653,668,893 → 298,371,722,765 and 317,562,631,897 → 298,375,119,046 (−6.070%/−6.042%). Use Rust 1.98 release, 16 codegen units, LTO off and set both worker controls in `drone` to 4. All four runs matched native SHA256 9c5cd8124fc6eb26c640430acaa92a690be9cd6ab66702804427ea8f53b93ee9. This cross-check does not change the primary one-thread instruction result.
- In the graph probe, the first 6,050,000 import attempts comprised 2,217,929 cached edges, 3,830,065 edges identified by a query and 2,006 ordinary-rule fallbacks. Repeated edge insertions are idempotent and included. Full stdout and exit status match the uninstrumented NumPy result. Neither probe measures unique pairs.
