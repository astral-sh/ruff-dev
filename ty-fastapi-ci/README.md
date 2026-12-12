# Does the FastAPI result apply to FastAPI's own pre-commit check?

Independent replay of [draft #106](https://github.com/astral-sh/ruff-dev/pull/106), ed96079c899bec438257b9110a956969b743de5e. This study holds the source SHA and both CLI binaries constant.

* `manifest` reproduces exactly the FastAPI workload from [the 53-project freeze](https://github.com/astral-sh/ruff-dev/blob/95cf5f3fff174d4ea7e8c3a0667564026f0959d3/ty-await/freeze), at db70c3c1a3369c2a0ae26ceb92239abaf305e17b. This is the only cell used for ty-ci-v1. The other 52 projects were not rerun here. See the PR for the corpus validation.
* `core312` retains the 11 distributions of the manifest but matches the exact versions of the lockfile including four older core packages (Starlette, OpenTelemetry API, IDNA and annotated-types).
* `package312` uses the same check path and Python 3.12 interpreter with FastAPI's own lockfile and all pre-commit dependencies.
* `root312` also uses the lockfile and 3.12 but checks the entire repository with its ty configuration.
* `precommit311` uses that root command, lockfile and the Python minor version specified by [FastAPI's workflow](https://github.com/fastapi/fastapi/blob/db70c3c1a3369c2a0ae26ceb92239abaf305e17b/.github/workflows/pre-commit.yml) and [hook](https://github.com/fastapi/fastapi/blob/db70c3c1a3369c2a0ae26ceb92239abaf305e17b/.pre-commit-config.yaml#L52). Timings exclude prek, uv, setup and compilation. Python installations differ from GitHub-hosted runners. We explicitly select the venv and run the two benchmark binaries in place of the locked ty executable.

## Reproduction

On Linux with the tools and versions in `machine`, unpack this directory as /workspace/replay. Clone FastAPI into /workspace/proj/fastapi and switch to the SHA above. Set up Rust environment variables in /workspace/ty-env.sh (an empty file suffices with rustup on PATH). Clone astral-sh/ruff at aa767877ceec82cce3b8359929443b0496303934 into /workspace/ruff. Run

```sh
cd /workspace/ruff
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty /tmp/base
git apply ../replay/pr.patch
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty /tmp/cand
CARGO_PROFILE_DEV_DEBUG=0 cargo +1.98.0 test --locked -p ty_project --lib
cd /workspace/proj/fastapi
uv venv --python 3.12.14 .venv
uv pip install --no-deps --python .venv/bin/python -r ../../replay/req
uv pip freeze --python .venv/bin/python >../../replay/actual
uv export --frozen --extra all --no-emit-project >../../replay/locked
uv venv --python 3.12.14 /workspace/core
uv pip install --no-deps --python /workspace/core/bin/python -r ../../replay/core-req
uv venv --python 3.12.14 /workspace/precommit
uv venv --python 3.11.16 /workspace/ci311
for v in /workspace/precommit /workspace/ci311
do
  uv pip install --no-deps --require-hashes --python "$v/bin/python" -r ../../replay/locked
  uv pip install --no-deps --python "$v/bin/python" -e .
done
cd /workspace/replay
bash native.sh
```

Local uv refused to sync with --locked because it wanted to update the lockfile. We exported the committed lock with --frozen and installed its packages with hash checks. ci-req and ci311-req record the actual installed packages. Neither project sources nor lockfile were modified.

## Analysis

bench.py audits the sorted file paths from separate verbose runs and compares both full raw diagnostic streams and exit status on every native run. Fresh processes report elapsed milliseconds, wait4 peak KiB, CPU milliseconds and voluntary and involuntary context switches in that order. Each batch has a fresh warm-up and independent shuffle of paired blocks across cells. AB/BA blocks in the first batch reverse to BA/AB in the second. A single thread runs on CPU 1 and four threads run on CPUs 1–4. Host counters bracket each batch in pre* and post*. report.csv uses median paired percentage reductions and takes each process's peak RSS in uninstrumented runs. MAD is median absolute deviation in percentage points. Low and high are descriptive 95% intervals from 5,000 paired block bootstrap draws. Delta KiB and percent compare medians of process peaks. `ranks` lists the size and prefix counts in the actual checked paths, then predicts promotion order from the heuristic. Counts in these Python files do not involve an incomplete UTF-8 character at the prefix boundary.

For instruction counts extract Debian valgrind_3.24.0-3_amd64.deb at /tmp/vg. Run bash verify-ir.sh and python bench.py ir. Two static ELF loops should give exactly 200,004 and 400,004 instructions. Each total is Cachegrind I refs across the full CLI run and all threads. Instrumented timing and RSS are discarded.

FastAPI resolves its target Python to 3.11 from .python-version, even when the chosen environment runs 3.12. The minimal environments yield the same 15 missing-import errors except for the search path printed in each. Every pre-commit dependency environment yields “All checks passed!” on pinned main.

The *.first files show the first 16 logged calls to check_types, which follow scope prefetch. Their order need not equal the dispatch order. `coverage` names each omitted workload. The PR changed only code that reorders jobs in an initial parallel full check, and added a test. Rotating in increasing index order preserves the positions of all unprocessed selections. There are no changes to single-thread scheduling, solver logic, allocator selection or other inference code. Scheduling can still expose existing inference order effects. See the PR for its investigation of Django.

Run `bash confirm.sh` from this directory after the original study to repeat the longer pre-commit check. That check drew identical-main controls and real comparisons in random order within each batch, preserving alternating order in each. Run `python steal.py` for CPU steal and cgroup throttling per batch. The guest had no concurrent builds or other experiments. CPU steal across the four selected virtual CPUs was 3.02%, 3.57%, 4.25% and 3.85% in batches 0 through 3. The data retain host noise.

## Independent measurements

| FastAPI check | Threads | Pairs per batch | Gain 1 / 2 | Δ peak KiB 1 / 2 | Δ peak % 1 / 2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| manifest | 4 | 120 | +4.08% / +4.90% | +1370 / +1316 | +1.33% / +1.28% |
| manifest | 1 | 10 | +10.55% / -0.81% | +164 / +82 | +0.17% / +0.09% |
| core312 | 4 | 120 | +4.60% / +6.34% | +1218 / +1442 | +1.19% / +1.41% |
| core312 | 1 | 10 | +8.54% / +1.70% | +278 / +268 | +0.29% / +0.28% |
| package312 | 4 | 120 | +6.27% / +5.43% | +1578 / +1314 | +1.39% / +1.15% |
| package312 | 1 | 10 | +8.23% / +9.68% | +362 / +128 | +0.33% / +0.12% |
| root312 | 4 | 36 | +0.38% / +2.88% | +164 / +246 | +0.06% / +0.08% |
| root312 | 1 | 10 | +2.08% / -5.39% | +710 / -1774 | +0.24% / -0.60% |
| precommit311 | 4 | 36 | -6.43% / +1.23% | +58 / +138 | +0.02% / +0.05% |
| precommit311 follow-up | 4 | 120 | +1.92% / +0.38% | +28 / +54 | +0.01% / +0.02% |
| precommit311 | 1 | 10 | +7.81% / -4.28% | +152 / +46 | +0.05% / +0.02% |
| control follow-up | 4 | 30 | -2.19% / -2.51% | -206 / +314 | -0.07% / +0.11% |

The manifest FastAPI ty-ci-v1 scores were +4.08% at four threads and −0.81% at one thread. Neither cleared 5% here. Four-thread paired MAD was 10.92 / 14.89 percentage points. Cachegrind showed reductions of 0.783% / 0.764% at four threads and −0.00023% / +0.00205% at one thread. All 91 ty_project tests passed. The entire diagnostic streams, status and file lists matched in every environment. The one-thread scheduler is unchanged and those small batches were noisy.

The package-only gain persisted with all the dependencies and no diagnostic errors. On switching to the 1,125-file root check, the two telemetry modules fell to size ranks 35 and 89, outside the 16-file window. Initial ranks changed from 0, 3, 8, 13 in the package check to 0, 1, 5, 8 in the root check. Relative improvements can also shrink as the total amount of work increases. This comparison cannot separate the effect of specific modules from extra work. The larger four-thread root check on 3.11 gave 95% intervals [−1.75, 4.57]% and [−1.00, 3.67]%, with median peak RSS increases of 28 / 54 KiB. Neither the initial slowdown nor a 5% improvement reproduced.

An exploratory pooled four-thread analysis estimates that broadening the path from package to root with fixed lock and Python 3.12 reduced the gain by 3.42 percentage points (95% interval 0.39–8.22). Other individual differences were inconclusive. Run `python interactions.py` to pool paired observations across the two original batches and resample two-pair blocks independently within each batch and environment. Intervals are descriptive, without multiple-comparison adjustment. Pooled observations and supplemental environments are excluded from grading.
