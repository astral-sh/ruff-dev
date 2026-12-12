# Secondary checks for draft #106

Independent ty-ci-v1 experiment on Uvicorn and HTTPcore (2/53 projects). To test the possible Uvicorn regression and secondary HTTPcore gain, compare base aa767877ceec82cce3b8359929443b0496303934 to the same commit with the diff of PR #106 applied. Linux x86-64 Xeon Platinum 8573C KVM, four CPU quota. Host contention varies. A monotonic clock measured elapsed time around Popen and wait4. Linux wait4 supplied uninstrumented peak RSS in KiB. The .csv files give median peaks, absolute KiB and relative changes, paired reduction and median absolute deviation in percentage points. See .raw for every pair. Negative indices denote warmup. Native exit and complete stdout and stderr digests checked on every run. Separate .audit compares sorted paths from verbose CLI logs. Freeze and exact check paths in corpus/env.json. Baseline rebuilt in the same directory as candidate and verified byte-identical to the saved executable.

Set the current directory to /workspace containing the files in this directory. Populate iw-src from git archive of the pinned baseline. Install Rust 1.98.0 and uv. Set up Valgrind 3.24 at /tmp/v/usr or change the prefix to your local installation in tri-h/cache.py and iw-verify. Commands are

```sh
mkdir projects
python corpus/replay.py
cd iw-src
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty ../tri-base
patch -p1 < ../j106.patch
cargo +1.98.0 build --release --locked -p ty
cargo +1.98.0 test --release --locked -p ty_project --lib
cp target/release/ty ../j106
cd ..
sed s/callgrind/cachegrind/g iw-verify | bash
for n in uvicorn httpcore
do
    ln j106 j106-$n
    bash pred-repro j106-$n $n j106-$n 160
    python pred-blocks.py j106-$n.raw j106-$n.aa.raw
    python jgrade.py j106-$n
    python jgrade.py j106-$n.aa
done
```

All 91 ty_project tests passed. Two independent batches per project and thread count. Alternate launch order within each warmed block. Randomly intersperse eight identical-binary control blocks (.aa) and eight treatment blocks. Swap two executable path roles equally across blocks. Pin process to CPUs 0–3. Each batch has 160 treatment and 80 control pairs at four threads, 16 each at one thread (scheduling change inactive). No dropped observations. See .intervals for descriptive 95% intervals resampling entire blocks within each placement. Separate four-thread Cachegrind Ir counts serialize workers and do not enter wall scores. Freestanding loop in jcal confirmed expected 2004 and 20004 instructions.

| Project (four threads) | Wall reduction batches 1 / 2 | Identical-binary control | Peak RSS change, KiB (%) |
|---|---|---|---|
| Uvicorn | −10.27% / −2.51% | −2.52% / −0.23% | +154 (+0.22%) / +200 (+0.29%) |
| HTTPcore | +1.84% / +1.75% | −0.86% / −0.83% | +116 (+0.20%) / +110 (+0.19%) |

Uvicorn slowed down in both batches and both executable placements. The estimated penalty is unstable. Its paired CPU utilization (CPU seconds per wall second) fell 2.91% and 2.15%. HTTPcore CPU utilization rose 1.41% and 2.38%, and it took about 100 fewer voluntary context switches per process. Neither project qualifies in this comparison. The 45 Uvicorn and 31 HTTPcore files, exits, and diagnostics matched. These measurements supplement the separate FastAPI and Gradio benchmarks in #106.
