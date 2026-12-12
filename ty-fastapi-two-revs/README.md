# Draft 106 on two FastAPI revisions

Independent ty-ci-v1 replication against aa767877ceec82cce3b8359929443b0496303934, Rust 1.100.0 (0ef1bc386), Xeon Platinum 8573C Linux. Frozen FastAPI db70c3c1 is fast-frozen. Nearby a11076c7 is fastapi. The latter changes context-manager inference in dependencies/utils.py and the installed opentelemetry-api version from 1.46.0 to 1.46.1. This comparison cannot isolate either difference. One of 53 projects. No suite or instruction claim.

Frozen four-thread default score **4.999333%**, just below 5%. The nearby revision scores **4.5262%**. These directional gains alone do not warrant accepting the roughly 2% higher median peak RSS. The 1T control bypasses the scheduling change. Values below are per batch. Positive wall reduction means faster. Positive memory deltas mean higher median native peak.

## Default release
|Project|Threads|Wall reduction %|Wall score %|MAD pp|Peak RSS change KiB|Peak RSS change %|4-thread instruction reduction %|
|---|---|---|---|---|---|---|---|
|fast-frozen|4|+5.1164/+4.9993|+4.9993|+5.1473/+2.8395|+2072.0000/+2276.0000|+2.0325/+2.2357|+0.693/-0.111|
|fast-frozen|1|+2.3219/+2.0292|+2.0292|+7.4258/+11.2985|+598.0000/+672.0000|+0.6363/+0.7160|—|
|fastapi|4|+4.6290/+4.5262|+4.5262|+3.0008/+3.6549|+1986.0000/+2216.0000|+1.9456/+2.1750|+0.720/+0.766|
|fastapi|1|+1.2388/+0.2589|+0.2589|+8.8623/+8.6942|+574.0000/+642.0000|+0.6104/+0.6829|—|

## LTO off
|Project|Threads|Wall reduction %|Wall score %|MAD pp|Peak RSS change KiB|Peak RSS change %|4-thread instruction reduction %|
|---|---|---|---|---|---|---|---|
|fast-frozen|4|+4.86/+4.88|+4.86|+4.99/+4.07|+1616.00/+1692.00|+1.59/+1.67|+0.547/+0.625|
|fast-frozen|1|+4.96/-2.60|-2.60|+4.33/+6.40|-44.00/+120.00|-0.05/+0.13|—|
|fastapi|4|+5.36/+4.99|+4.99|+3.20/+3.07|+1926.00/+1602.00|+1.90/+1.58|+0.368/+0.556|
|fastapi|1|-1.95/+1.75|-1.95|+4.92/+4.46|+18.00/+154.00|+0.02/+0.16|—|

## Reproduction

Extract raw.tgz under /workspace/replay. Move saved *.results and *-raw.jsonl aside before running again. Check out pinned Ruff as ruff. Use the two FastAPI commits in freeze.json. Clone fast-frozen directly under replay. Clone fastapi under /workspace/proj and symlink it into replay. In each, create .venv with CPython 3.12.14 and install the corresponding lock with uv pip install --no-deps -r /workspace/replay/NAME.lock. Run these commands from replay after warming Cargo's registry.

    python verify.py
    mkdir default bin
    unset CARGO_PROFILE_RELEASE_LTO
    cd ruff
    cargo build --release --locked --offline -p ty
    cp target/release/ty ../default/base
    git apply ../await106.diff
    cargo build --release --locked --offline -p ty
    cp target/release/ty ../default/afat
    cd ..
    taskset -c 0-3 python afat-bench.py afat 12 96 fast-frozen fastapi >afat.results

Reverse the diff. Repeat both builds with CARGO_PROFILE_RELEASE_LTO=off and copy to bin/base and bin/await106. Run taskset -c 0-3 python bench.py await106 12 64 fast-frozen fastapi >await106.results. With the patch, cargo test --release --locked --offline -p ty_project --lib passed 91 tests. Unmodified and patched arms had identical files (54), exit and full stdout/stderr in all native runs within each revision. Separate LTO-off post-check probe recorded matching displayed types for 36,383 / 36,396 expressions. Display parity is a supplemental check.

Per process columns in raw data are wall milliseconds, native peak KiB from wait4, user and system seconds, voluntary and involuntary context switches. Negative pair indices are warmups. Each batch reports 100 times one minus the median paired candidate/baseline ratio. The score is the smaller reduction. MAD is measured in percentage points. Descriptive 95% bootstrap intervals use 5,000 resamples of two-pair blocks. The supplemental Cachegrind instruction counts cover whole processes with four ty workers, calibrated using a static assembly loop. With Valgrind unpacked under /tmp/vg, run python afat-count.py afat fast-frozen fastapi and python readers.count.py await106 fast-frozen fastapi. Timing and memory figures exclude all instrumented runs.
