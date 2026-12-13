# Independent four-thread run

Both executables came from the same source-archive path so their version string was `ty unknown`. The host was a Linux 6.18.57 Intel Xeon Platinum 8573C with a four-CPU quota. See `sha`, `np.freeze` and `compiler`. From a checkout containing the patch commit and the pinned parent, prepare both executables as follows.

```sh
mkdir /workspace/vld
git archive 91da9cefa4ea5c9582a03ee75846139db9425e34 | tar x -C /workspace/vld
git diff --abbrev=10 91da9cefa4ea5c9582a03ee75846139db9425e34 9f2d2f9e1f5e4a5bec8ecde58d84da90e3a8cb50 > /tmp/v6peer.diff
cd /workspace/vld
source /workspace/ty-env.sh
export CARGO_PROFILE_RELEASE_LTO=off CARGO_TARGET_DIR=/workspace/vld/target
cargo +1.98.0 --config ~/.cargo/config.toml build --locked --release -p ty
cp target/release/ty /tmp/vldref
git apply /tmp/v6peer.diff
cargo +1.98.0 --config ~/.cargo/config.toml build --locked --release -p ty
cp target/release/ty /tmp/vldpeer
cd /workspace/proj/numpy
export BENCH=/workspace/ov/proof
python "$BENCH/bench.py" /tmp/vldref /tmp/vldpeer 1 0
python "$BENCH/bench.py" /tmp/vldref /tmp/vldpeer 4 0
python "$BENCH/ind/peer.py" > /tmp/first
python "$BENCH/ind/peer.py" > /tmp/second
```

The independent reviewer transcribed the measurement loop in `peer.py` with constants for the project, builds and threads. The timed processes combine stderr and stdout. The verification runs hash the sorted, NUL-separated checked paths from debug logging and full stdout. The logs in `verify` and `verify1` record the original checks. The digest of the combined timed output matches the verified stdout digest in both batches.

The raw data pairs are always in baseline, candidate order. Within each observation the fields are wall milliseconds, peak RSS in KiB, exit code, SHA-256 of the combined output, CPU milliseconds, voluntary context switches and involuntary context switches. An even, zero-based pair ran baseline first. The two UTC clock files give the start and finish of each batch. The runner disconnected before completing a one-thread timing series. The other runner independently rebuilt and timed both thread counts.
