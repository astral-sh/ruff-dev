# Independent audit of scheduling by bundled imports

A [longer independent Black replay](BLACK.md) found four-thread slowdowns of 0.86% and 1.54% across two fresh batches of 128 pairs. The initial 17% slowdown reported below did not repeat.

Full checks of all 53 frozen projects covered 40,436 files at each of one and four threads. [Peak RSS in KiB](bundled.csv) gives uninstrumented medians per project, absolute and relative changes and pair counts. The largest observed increase after repeats was 1.50% (1,098 KiB) at four threads on markitdown. All checked path multisets, statuses and native stderr matched. All stdout matched directly except [Django at four threads](exceptions.md). Both candidate variants there exactly reproduced on four-thread main. Django has 909 files and this patch skips projects with over 64. A post-check type probe at four threads matched all 320,405 expression records in all 13 potentially affected projects (483 files). Type display can hide some internal distinctions. Repository tests in ty_project passed on both main (90) and the patch (91). The reference binary from the prepared runner matched a fresh main rebuild byte for byte.

## Timing

This independent FastAPI replay **did not confirm a 5% gain**. The CPU was an Intel Xeon Platinum 8573C guest with five vCPUs and a four-CPU quota. Nothing else intensive ran in the guest during timing. CPU steal from the host reached about 30% during part of a batch. Host contention limits all wall-time evidence from this runner.

| Threads | Pairs per batch | Reduction 1 | Reduction 2 | Score | Paired ratio MAD, pp |
|---|---|---|---|---|---|
| 4 | 128 | −0.73% | +0.76% | −0.73% | 15.01, 16.19 |
| 1 (change inactive) | 24 | +8.11% | −4.28% | −4.28% | 14.66, 15.50 |

[FastAPI summary](bundled.summary) includes block bootstrap intervals (2,000 adjacent AB/BA resamples), RAM, switches and CPU. Relative CPU utilization rose 4.19% and 2.27% by geometric means of paired CPU÷elapsed ratios. Four-thread instruction counts increased 0.247% and 0.131% in two full-check ABBA pairs using Cachegrind 3.24.0, verified on static assembly loops of 20,004 and 40,004 instructions. Valgrind serializes workers.

[Other potentially affected projects](regressions.csv) have single four-thread batches only. Negative reductions are regressions. Black showed a 17.18% slowdown with MAD 4.87 pp. Typer and Flask also had double-digit slowdowns with larger variability. Treat these as screening signals. No suite score or instruction win is claimed. On markitdown the first one-thread RSS sample rose 2.31%. Repeating 16 pairs showed a median decrease of 0.37%. The repeat overlapped compilation, so its elapsed times are excluded.

## Replay

Extract [raw.tgz](raw.tgz) under /tmp/bi. Use unmodified astral-sh/ruff at aa767877ceec82cce3b8359929443b0496303934 in /workspace/test. Install CPython 3.12.14, uv 0.12.19, gcc and rustc 1.98.0 (88d9e12ae). Counts assume Debian Valgrind 3.24.0 in /tmp/vg. The build script omits the runner's local cargo mirror and offline flag. Both binaries use the same locked release profile with LTO off. Allocator settings are unchanged.

```sh
cd /tmp/bi
curl -fsSL https://raw.githubusercontent.com/lolpack/type_coverage_py/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json -o /tmp/manifest
cp freeze /tmp/freeze
python3 replay.py
bash build main
cp main /tmp/base
git -C /workspace/test apply /tmp/bi/bundled.diff
bash build bundled > build.log 2>&1
bash run
bash control
bash next
bash bundled.more >bundled.extra
THREADS=1 python3 bench.py 16 bundled markitdown >>bundled.extra
THREADS=4 python3 bench.py 10 bundled markitdown >>bundled.extra
python3 table.py bundled
python3 reg.py
python3 report.py bundled
python3 efficiency.py bundled
python3 djangoRetry.py bundled
(cd cases-exception && bash mini.sh)
git -C /workspace/test apply -R /tmp/bi/bundled.diff
git -C /workspace/test apply /tmp/bi/probe.diff
(cd /workspace/test && CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 build --locked --release -p ty)
cp /workspace/test/target/release/ty probe
python3 probeRun.py
```

Freeze records exact revisions, commands, interpreter builds and installed packages. The freeze file was regenerated and compared before running (SHA-256 f802160cf1810ea34a41de815df17b68bc730dc92d29429ab67e39e81368b103). Use UV_NO_CONFIG=1 for freezing. The replay script needs a fresh /workspace/proj. Interpreter build strings may differ between machines.

Each row in bundled.T.B gives project and thread count T, warmups, and ordered pairs. Fresh CLI executions through a common symlink alternate AB/BA starting in opposite orders in batches B=0 and 1. Each process record contains elapsed milliseconds from spawn through wait4, child peak RSS (KiB), exit status, SHA-256 digests of full stdout and stderr, total CPU milliseconds, voluntary and involuntary switches. Score uses the smaller reduction in the median paired ratio.

The separate correctness audit uses native CLI checks, then TY_LOG=ty_python_semantic::types=debug to hash the sorted multiset of checked file paths. On this runner some audit commands overlapped compilation or other one-thread audit calls. Only native RSS and validation are used from these runs. All projects in the active size range had at least 10 additional four-thread RSS pairs. The expression probe adapts [the probe for PR #106](https://github.com/astral-sh/ruff-dev/blob/95cf5f3fff174d4ea7e8c3a0667564026f0959d3/ty-await/makeProbe.py). It switches schedules in one auxiliary executable and records path, range and optional displayed type in deterministic file order after checking. Probe time and memory are excluded.
