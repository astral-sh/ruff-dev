# Instance assignments and parallel file checks

These are full-project CLI measurements of `g.patch` against [aa767877](https://github.com/astral-sh/ruff/tree/aa767877ceec82cce3b8359929443b0496303934). This scheduling policy starts some files with many apparent instance writes near the beginning alongside larger files. It changes the order on two of the 53 projects at four threads. It doesn't change the solver, allocator, set of jobs, or single-thread policy.

This is an alternative to scheduling by await expressions. Both bring FastAPI telemetry forward. They do not provide independent benefits on this workload. Applying this policy after [#99](https://github.com/astral-sh/ruff-dev/pull/99) also changes the latter's Black schedule.

## Results

Only FastAPI cleared the ty-ci-v1 wall-time threshold. Each score is the smaller reduction across two independent batches. Positive means faster. Each reduction uses the median paired candidate/baseline duration ratio. There is **no suite claim**.

| FastAPI four threads | Pairs per batch | Batch 1 | Batch 2 | Smaller gain |
| --- | ---: | ---: | ---: | ---: |
| Rust 1.98.0, LTO off, primary | 96 | 7.75% | 8.86% | 7.75% |
| Rust 1.100.1, LTO off, independent | 160 | 7.15% | 6.20% | 6.20% |
| Rust 1.98.0, LTO off, independent | 128 | 2.46% | 4.57% | 2.46% |
| Additional independent build | 160 | 2.81% | 2.51% | 2.51% |


An independent head-to-head study scored −0.32% (+3.24% and −0.32%), using balanced triples against the baseline and an alternative policy that prioritizes await expressions. The last two LTO-off results in the table support a modest gain below the 5% target. VM steal averaged 4.84% across the primary LTO-off comparisons. A runner with 1.36–1.56% steal returned 2.46%. Wall times vary considerably. Don't rely on the primary estimates to predict the benefit on a particular CI runner.

In the primary and independent 1.100.1 LTO-off runs, median voluntary context switches fell from 171–175 to 112–123. Median paired worker utilization (process CPU time / elapsed time) rose 4.24–6.13%. Both slower replications also found fewer switches and better worker utilization. Scheduling appears to increase overlap between jobs.

FastAPI's `telemetry/_asgi.py` and `security/http.py` have 13 apparent writes each in their first 32 KiB. The initial four files have five altogether in those prefixes. Large docstrings matter. Across the whole files, `routing.py` and `applications.py` contain 51 and 36 AST stores to `self` attributes despite only two and three prefix matches. The 51 stores occur on 49 lines. See `astcheck.py` and `fastapi-ast.csv`. The lexical signal misses some assignments and can match text in strings.

On Black, the policy starts `pytree.py` and `pgen2/parse.py` earlier. Four-thread reductions were 6.63% and 0.71%. At one thread the policy is bypassed. FastAPI one-thread results nevertheless ranged from +2.00% and +1.80% (primary) to −2.75% and −14.09% (independent 1.100.1).

## Replay

Raw primary and independent 1.100.1 pairs are included. The other studies are reported as summaries only. Extract all archives in this directory into `/tmp`. Use a fresh Linux workspace with CPython 3.12.14, uv 0.12.19 and Rust 1.98.0. The files `host-new` and `peer/machine` record compiler and machine details. `freeze` has revisions, commands, Python environments and dependencies for the 53 entries with install requested or dependencies in [the manifest at b1f86865](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). The independent `lock53` matches [the snapshot for draft #99](https://github.com/astral-sh/ruff-dev/tree/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci).

```sh
cd /tmp
python verify.py
git clone https://github.com/astral-sh/ruff /workspace/ruff
cd /workspace/ruff
git checkout aa767877ceec82cce3b8359929443b0496303934
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty /tmp/base
git apply /tmp/g.patch
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty /tmp/g
cargo +1.98.0 test --release --locked -p ty_project --lib
cargo +1.98.0 test --release --locked -p ty --test cli
cd /tmp
bash test-oracle.sh
python replay.py
python bench.py verify g fastapi black
for batch in a b; do
  THREADS=4 taskset -c 1-4 python bench.py 96 g fastapi black >g.$batch
  THREADS=1 taskset -c 1 python bench.py 12 g fastapi black >>g.$batch
done
python g-audit.py g >g-audit
python table.py g.a g.b
python parts.py g.a g.b
```

For the independent 1.100.1 build, use that Rust version with LTO off. Run each of `taskset -c 1-4 python b4.py 160 g fastapi` and `taskset -c 1 python b1.py 12 g fastapi` twice. Each runner warms both binaries before each batch, launches fresh processes alternately AB and BA, and verifies complete outputs and exit codes. Setup, builds and hashing are outside the timer. Each row retains baseline first even when execution order is reversed. Entries give elapsed milliseconds, native peak KiB from wait4, exit status, SHA-256 of full diagnostics, CPU milliseconds, voluntary switches and involuntary switches.

The summary `batches.csv` uses the median absolute deviation of paired ratios in percentage points. Its descriptive 95% intervals use 2,000 bootstrap resamples of adjacent AB/BA blocks with seed zero. Machine load for the primary batches is in `machineg`. The primary runner has five virtual CPUs and a four-core quota.

## Correctness and peak memory

All 53 projects and 40,436 files per thread count matched the pinned baseline at one and four threads. No missing projects or exceptions. Both binaries also matched the prior independent file and diagnostic hashes from draft #99. No times or peak RSS readings were reused from the prior audit.

The untimed audit compares fresh native process outputs and exit codes. Separate runs log the checked paths, which are sorted and hashed. RSS comes exclusively from uninstrumented processes. Other untimed checks or compilation could use the runner during the audit. See `rss.csv` for absolute and relative differences by project at each thread count. The native timing summaries also include peaks by batch. Follow-up `memory-only.py` measurements used 24 alternating native pairs per batch after warmup.

Only three projects had a single-run increase over 1%, all at four threads. FastAPI rose 3,540 KiB (+3.50%), then +132/+618 KiB (+0.13/+0.60%) in the primary timing batches and +566/+460 KiB (+0.55/+0.45%) independently. HTTPcore rose 1,188 KiB (+2.06%), then +120/+262 KiB (+0.21/+0.45%) in the follow-ups. Rich rose 1,292 KiB (+1.42%), then +196/−126 KiB (+0.21/−0.14%). Neither HTTPcore nor Rich changed file order. No multi-percent increase persisted.

The separate inference probe runs after the checks complete. To repeat, use a disposable patched checkout, run `python /tmp/probe-source.py` there, rebuild the release executable, copy it to `/tmp/probe-ty`, then run `python /tmp/probe-check.py`. These probes contribute no timing, instruction or RSS measurements. With the policy disabled and enabled, the full diagnostics and displayed type of each visited expression matched on both reordered workloads at one thread and in three repeats at four threads. That covers 82,627 expression records, including expressions without a type. The probe cannot rule out differences in internal representations.

All 93 project and 227 CLI tests passed on the pinned revision with the patch. An independent 93-test run used Rust 1.100.1. A generated stable-sort comparison checked 68,120 schedules with varying file counts, worker counts, thresholds and ties.

## Instruction fallback

Extract Debian's Valgrind 3.24.0 package under `/tmp/vg`, then run `bash cg.sh` and `python count.py g fastapi black` in `/tmp`. Counts cover the entire CLI process and four guest threads in ABBA order. Cachegrind serializes execution. The check uses two static programs with 103 and 203 instructions to verify the counter, and compares exit status and full output to the native run. The independent runner used the same verification and procedure in `peer/ins.py`, with Valgrind under `/tmp/v` and a copy of `freeze` at `/tmp/freeze.mine`.

No instruction improvement met the threshold. With LTO off, FastAPI instructions increased 0.007% and 0.002% locally and decreased 0.008% and 0.606% independently. Black used 0.523% and 0.615% more instructions locally.
