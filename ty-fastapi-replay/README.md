# Independent FastAPI comparison for [draft #106](https://github.com/astral-sh/ruff-dev/pull/106)

The four-thread improvement persisted below 5% in both release profiles on this runner. Each reduction uses the median paired candidate/baseline duration ratio after warmup. The ty-ci-v1 score is the smaller reduction. Positive values are faster.

| Rust 1.98 release profile | Threads | Pairs per batch | Reductions | Score | Ratio MAD in percentage points | Median peak RSS changes |
|---|---:|---:|---|---:|---|---|
| Default fat LTO | 4 | 128 | 3.73%, 3.78% | 3.73% | 8.02, 8.11 | +1264 / +704 KiB (+1.23 / +0.68%) |
| LTO off | 4 | 96 | 4.39%, 3.46% | 3.46% | 7.30, 4.69 | +924 / +564 KiB (+0.90 / +0.55%) |
| Default fat LTO | 1 | 16 | 0.06%, −5.41% | −5.41% | 12.35, 10.57 | +74 / +34 KiB (+0.08 / +0.04%) |
| LTO off | 1 | 16 | −8.21%, 0.52% | −8.21% | 14.09, 8.01 | −38 / +32 KiB (−0.04 / +0.03%) |

One-thread checks bypass the change. Four-thread controls with two identical copies of main had reductions of 2.09% and 0.07% (64 pairs, fat LTO), and −2.44% and 0.57% (48 pairs, LTO off). Each batch alternated order and the second batch began candidate-first. All timings are fresh uninstrumented processes. The binaries had fixed paths throughout, so systematic placement effects remain possible. Profiles ran sequentially.

With default fat LTO at four threads, the median paired utilization (CPU time divided by elapsed time) rose 4.15% and 5.06% while median paired CPU time rose 1.12% and 1.02%. This suggests better use of workers. Paired instruction reductions were +0.101% and +0.063% for fat LTO, −0.039% and −0.042% for LTO off. Neither qualifies.

## Data and replay

[Raw pairs, source diff, checked files, test output, environment freeze and scripts](./fastapi.tgz). SHA-256 `58fe96ea5af4d3b2d630b0d2aa1ccd31d2692dff69b1ed2940fe26397b708868`. Only FastAPI db70c3c was checked in this independent follow-up. The draft links the original 53-project audit. All 54 paths, full output streams and exit status matched in both profiles and at both thread counts. All 91 ty_project tests passed on the same patch with LTO off. The Linux runner reported Intel Xeon Platinum 8573C, five vCPUs and four cores of CPU quota. Native timing was pinned to CPUs 0 through 3. CPython 3.12.14, uv 0.12.19. The exact dependencies came from [the shared snapshot](https://github.com/astral-sh/ruff-dev/tree/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci).

Extract into a fresh benchmark environment with an empty /tmp and a clean astral-sh/ruff checkout under /workspace/ruff. Verify and analyze the recorded results before running the benchmarks again, as replay writes to the same paths.

```sh
tar -xzf fastapi.tgz -C /tmp
cd /tmp
python audit.py await fatawait
python summary.py
python robust.py
python grade.py await
python grade.py fatawait
python replay.py fastapi
UV_NO_CONFIG=1 python bench.py freeze _ fastapi | diff - minefreeze
cd /workspace/ruff
git checkout --detach aa767877ceec82cce3b8359929443b0496303934
build() {
    cargo +1.98.0 build --release --locked -p ty
    cp target/release/ty "/tmp/$1"
}
export CARGO_PROFILE_RELEASE_LTO=off
build base
git apply /tmp/await.patch
build await
cargo +1.98.0 test --release --locked -p ty_project --lib
bash /tmp/run.sh off
git apply -R /tmp/await.patch
unset CARGO_PROFILE_RELEASE_LTO
build fatbase
git apply /tmp/await.patch
build fatawait
bash /tmp/run.sh fat
```

I used Cargo's registry mirror via `--config ~/.cargo/config.toml`. The recorded timing rows hold elapsed milliseconds, wait4 maximum RSS in KiB, exit status, separate stdout and stderr SHA-256 hashes, CPU milliseconds, voluntary and involuntary context switches. `robust.py` uses 2000 bootstrap resamples of consecutive four-pair blocks. No observations were removed.

Four-thread instruction counts covered the full check with Valgrind 3.24.0 Cachegrind in ABBA order, with `--fair-sched=yes`. They are separate from wall-time scores. With Debian's 3.24.0-3 package extracted under /tmp/vg, verify the counter and rerun the paired counts as follows. The static loop gave exactly 2,000,004 instruction references.

```sh
cd /tmp
gcc -nostdlib -static calibrate.s -o loop
VALGRIND_LIB=/tmp/vg/usr/libexec/valgrind vg/usr/bin/valgrind --tool=cachegrind ./loop
python orig-ir.py await fastapi >out/ir-await
python fatir.py fatawait fastapi >out/ir-fatawait
```
