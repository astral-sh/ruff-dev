# Reproducing the NumPy comparison

The [raw timing summary](summary.csv) covers three independently built comparisons on equivalent hardware. Only the first runner's four-thread check of the frozen NumPy development commit clears the 5% threshold twice. No suite-wide speedup is claimed.

| Workload | Runner | Threads | Batch 1 reduction | Batch 2 reduction | Smaller reduction |
| --- | --- | ---: | ---: | ---: | ---: |
| NumPy ec88ac9 | [Independent](ind/README.md) | 4 | 5.87% | 7.29% | 5.87% |
| NumPy ec88ac9 | Second | 4 | 2.62% | 4.54% | 2.62% |
| NumPy ec88ac9 | Second | 1 | 2.36% | 3.75% | 2.36% |
| NumPy ec88ac9 | [Third](mrpeer6/README) | 4 | 4.52% | 5.53% | 4.52% |
| NumPy 2.5.5 | Second | 4 | 0.56% | −0.79% | −0.79% |

The third runner enabled incremental compilation for both release builds. Compare baseline and candidate only within each batch. No batches from different machines were combined.

These measurements use the pinned [53-project manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json) and the [existing freeze](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md). See `freeze` for each worktree revision, CLI path, Python build and complete dependency list. The NumPy check uses Python 3.12.14. The separate 2.5.5 release uses the same Python environment.

Place this benchmark directory at `/workspace/ov/proof`. Prepare a clean checkout of Ruff 91da9cefa4ea5c9582a03ee75846139db9425e34 at `/workspace/ov/src`. Fetch the implementation commit and export its diff with ten-character blob IDs to `candidate.patch` in the proof directory. Its SHA-256 must be 571761c62f43f532ba25f75239cdecc2382a6bb78387f39726aeb5767b32c93c. The build script uses the local Cargo mirror and cache initialized by `/workspace/ty-env.sh`. On a different runner adapt these paths and populate the cache or remove `--offline` from both commands.

```sh
cd /workspace/ov/proof
git -C ../src fetch https://github.com/astral-sh/ruff-dev 9f2d2f9e1f5e4a5bec8ecde58d84da90e3a8cb50
git -C ../src diff --abbrev=10 HEAD FETCH_HEAD >candidate.patch
git clone https://github.com/numpy/numpy /workspace/proj/numpy
git -C /workspace/proj/numpy checkout ec88ac9a2edd5dddf1503f1f152229bc23a9b6fb
git clone --branch v2.5.5 --depth=1 https://github.com/numpy/numpy /workspace/ov/stable
jq -r 'select(.name == "numpy").packages[]' freeze >/tmp/numpy-deps
uv venv --python 3.12.14 /workspace/proj/numpy/.venv
uv pip install --python /workspace/proj/numpy/.venv/bin/python --no-deps -r /tmp/numpy-deps
ln -s /workspace/proj/numpy/.venv /workspace/ov/stable/.venv
bash build.sh
flock -x /tmp/quiet.lock bash run.sh
```

Each batch warms up both executables and starts fresh processes alternating baseline then patch and patch then baseline. Batch zero compares the actual checked file names, exit codes and complete stdout and stderr. Debug logging to list files runs separately. Each subsequent process's full stdout, stderr and exit status must match the warmup. Reports list baseline first in every pair. Durations in seconds exclude setup, build and output hashing. Peak RSS is measured via wait4, in KiB. The comparison uses the median paired ratio. The score is the smaller reduction in the two batches. SD and range describe paired ratios. Positive RSS changes mean more memory.

The initial benchmark was interrupted. These primary timings are a fresh series on a different runner. No interrupted samples contribute to scores. The matching Rust 1.98.0 release builds use link-time optimization off for both executables. No allocator changes were made.

Run the relevant tests in the patched checkout.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo +1.98.0 --config ~/.cargo/config.toml test --locked -p ty_python_semantic -p ty_ide -p ty --tests
```


See [the independent measurements](ind/README.md) for the source-archive build, raw data format and qualifying run. Recalculate [the summary](summary.csv) for all three runners with this command.

```sh
python summarize.py ind/batch* t4b[12] t1b[12] mrpeer6/ma6.[ab] stable-t4b[12]
```

## Instruction feedback

A separate reviewer counted application instructions from all executed basic blocks with DynamoRIO, summed across threads. Full NumPy checks used one thread. Calibration produced exactly 2,000,004 and 4,000,004 instructions on static loops and a difference of 8,000,000 in a four-thread test. Counts can differ from Cachegrind for REP and partial blocks. The reviewer reused two independently measured baseline runs in a separate study. Status, files and complete output matched.

| Pair | Baseline | Candidate | Reduction |
| --- | ---: | ---: | ---: |
| 1 | 317,495,325,778 | 303,259,680,234 | 4.4837% |
| 2 | 317,498,247,302 | 303,259,221,272 | 4.4848% |

A reviewer using the default release profile with fat LTO completed one pair before losing their runner, 244,978,442,225 to 234,552,454,678 instructions (4.26% fewer). None of the instruction measurements contributes to the wall-time score.

## Test results

The semantic, IDE and CLI test command above passed 4,214 tests with 37 ignored. The initial runner was lost after these tests completed. Independent reviewers repeated the semantic and IDE tests, then compared generated overloaded calls including bound receivers, partial applications and variadic arguments. An independent probe of 180 class definitions exercised 4,500 reveals with identical inferred types and complete diagnostics at both thread counts.

## What disappears

Run `python ../proof/count.py` in the clean patched checkout after benchmarking. This temporarily logs each rejected candidate, builds a separate executable and restores the source. It verifies the instrumented one-thread process produced exactly the reference diagnostics and status. These events do not affect the uninstrumented measurements. See `counts`.

| Rejected candidate | Occurrences | Argument-loop iterations avoided |
| --- | ---: | ---: |
| No need to reconstruct failed generic inference at the call site | 49,055 | Excluded from this count |
| A previous candidate already matched | 271,469 | 368,801 |
| A later candidate matched | 418,121 | 549,544 |

The last two rows count 918,345 skipped argument-loop iterations, including synthetic receivers. A single iteration can handle multiple unpacked arguments. When no direct candidate matched, we had to recover 1,180 failed specializations and resume 18,941 partially validated overloads for 29,920 further argument-loop iterations.

## Corpus checks and regression screens

See the [independent audit](corpus/read.md) for instructions on restoring all 53 environments and reproducing both thread counts. The [independent table](corpus/p6.rss.tsv) gives the checked file count and the absolute and relative change in native peak RSS for each project and thread count.

On the second wall-time runner we also verified every project with four threads. We warmed the two executables with the logging runs and took one native pair for each project outside NumPy. Each `screen4` entry gives the file count, path digest, exit code and stdout hash. Each native row contains elapsed seconds, peak RSS in KiB, CPU seconds, exit status and hashes of stdout and stderr. Baseline comes first in the records. The validation compares all bytes on both streams.

These are noisy regression screens. [The initial table](screens.csv) shows the unconfirmed, single-pair differences. We repeated projects with a time increase of at least 5% or an RSS increase of at least 1.5%, using ten warmed pairs. [The repeat table](repeats.csv) reports signed percentage increases, absolute increases in KiB and standard and median absolute deviation in percentage points. We did another independent batch and separate one-thread batches for urllib3 and Streamlit. [These controls](controls.csv) use the same sign convention. Positive numbers mean a regression in these tables.

```sh
cd /workspace/ov/proof
taskset -c 1-4 python screen.py 1 >screen4
bash repeat.sh
VERIFY=0 taskset -c 1-4 python screen.py 10 streamlit urllib3 >repeat4b
for b in 1 2
do
    THREADS=1 VERIFY=0 taskset -c 1-4 python screen.py 10 streamlit urllib3 >repeat1b$b
done
python summarize-corpus.py repeat4b repeat1b[12] >controls.csv
python control-ir.py >ir-control
```

The largest observed slowdown across both follow-up batches was urllib3 with four threads, +7.52% and +2.66%. The paired ratios had SDs of 9.99 and 8.90 percentage points. With one thread urllib3 was 0.74% and 8.40% faster. Streamlit with four threads was 4.36% slower then 0.59% faster. One thread was 0.03% and 0.65% slower. The other timing outliers from the four-thread screen fell below 1.4% slowdown on repetition. FastAPI and HTTPX went from +1.55% and +1.67% peak RSS on the first pair to +0.67% and +0.48% on ten pairs.

All 53 projects and 40,436 files passed the independent file, status and complete-diagnostic comparison at each thread count. Comparing between thread counts, [Django](corpus/django.sbase.diff) and [Ray](corpus/ray.sbase.diff) report different diagnostics even on the baseline. The patch reproduced those differences exactly. See [the output hashes by build](corpus/cross). All separate four-thread checks also matched the independent audit. No exceptions were required.

The independent median across projects of the RSS change was −0.264% with one thread and −0.231% with four. MarkItDown with one thread was the only increase of 1.5% or more in that audit, +1,792 KiB (+2.81%). Two warmed repeats of ten pairs each found −240 KiB (−0.37%) and −120 KiB (−0.19%). See [the initial repetition](corpus/markit.repeat) and [the second repetition](corpus/p6.repeat).

## Related changes

[Ruff #31590](https://github.com/astral-sh/ruff/pull/31590) keeps pending checks for entire overloads skipped before direct matching. [#31591](https://github.com/astral-sh/ruff/pull/31591) and [#31788](https://github.com/astral-sh/ruff/pull/31788) use earlier literal and variadic mismatches. This change retains progress inside a candidate once ordinary inference or argument validation has actually rejected it.

[ruff-dev #80](https://github.com/astral-sh/ruff-dev/pull/80) computed and stored failed specializations and mapped errors back to individual arguments. Here the shared query can indicate rejection without producing a call-site specialization or indexed rejection details. Recovery still uses the original arguments when required. The tests exercise callers that need more than a yes-or-no answer.

[Ruff #30483](https://github.com/astral-sh/ruff/pull/30483) reuses assignability checks and [#31108](https://github.com/astral-sh/ruff/pull/31108) reuses completed calls. [ruff-dev #105](https://github.com/astral-sh/ruff-dev/pull/105) changes which argument expressions need a specialized context. [charliermarsh/ruff-dev #29](https://github.com/charliermarsh/ruff-dev/pull/29) targets overload filtering. This patch leaves expression inference, disambiguation and solver logic in their existing owners.

The control runs used Cachegrind 3.24.0 with cache and branch simulation disabled, alternating order at one thread. [The driver](control-ir.py) checks the counter on two static loops and validates both streams and exit codes against the native process. [Raw instruction counts](ir-control) changed by −0.174% and −0.169% for Streamlit and by −0.038% and −0.039% for urllib3. These small one-thread changes cannot resolve the uncertainty in four-thread wall time.

## Final revision

The measured diff is [9f2d2f9](https://github.com/astral-sh/ruff-dev/commit/9f2d2f9e1f5e4a5bec8ecde58d84da90e3a8cb50). [29c36a5](https://github.com/astral-sh/ruff-dev/commit/29c36a5bd8ceb3e721ae571b5a8c299cfd084167) addresses Clippy's documentation and formatting warnings and records why the tracked function needs an optional result during cycles. The diff at 29c36a5bd8 against the pinned baseline has SHA-256 ac2e7327e4cd8346589cc728ae0526d29d7f645ab3553608fb5fe098c251b059.

We reapplied that diff to the same baseline checkout, rebuilt with the same flags and compared the complete executable byte for byte with the one used for timings. They match exactly on the second runner. See [the SHA-256 digests](lintsha). The [final source test run](tests) also passed all 4,214 tests with 37 ignored. Clippy completed with the repository's existing unknown-lint and manifest warnings on Rust 1.98.0.

As a separate cross-check we also rebuilt both source revisions on the second runner using the independent reviewer's `/workspace/vld` source-archive layout. These two executables were again [byte-identical](archive-sha). Their common hash differs from the qualifying runner's binary hash. The independent timings use the original measured revision.

The [third commit](https://github.com/astral-sh/ruff-dev/commit/b2da9907b9d9c5e2f0649e3d3959fec0989ac3ea) removes a blank line from the Markdown test, as required by Ruff 0.17.6. All Rust source files remain identical to 29c36a5bd8. Both `overloads.md` tests passed again. The diff at that revision against 91da9ce has SHA-256 e04f9b0810b9879f071b5c8325f030a78425291e69e3244d3c887781368a30dd.

[bf85d511e6](https://github.com/astral-sh/ruff-dev/commit/bf85d511e62e4abd3a80cb8e93f8de168ec94780) also wraps the test prose to the column limit used in CI. It leaves all Rust source files and the Python code examples unchanged. Both overload Markdown tests passed again. The cumulative diff against 91da9ce has SHA-256 8f9a278bf37a772ba0a650fa38d84c95864500294fd8c72af9b9ffe06baa3cdc.
