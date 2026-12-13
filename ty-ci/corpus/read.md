# Independent audit of deferred overload recovery

Restore the benchmark freeze from astral-sh/ruff-dev at
ba2446ce4dfd29149e4e7ec93e59d1920f212226. Copy its manifest, freeze,
bench.py and replay.py to /tmp and run python replay.py using Python 3.12.14.
Project worktrees live in /workspace/proj. Compare the output of
UV_NO_CONFIG=1 python bench.py freeze _ $(ls /workspace/proj) against freeze
by project name. All 53 Git revisions, commands, Python versions and
dependency lists match exactly.

Create /workspace/tfaudit and copy manifest, freeze, the audit scripts and
p6.patch there. From a clean checkout of Ruff at
91da9cefa4ea5c9582a03ee75846139db9425e34 in /workspace/tfaudit/src, run

```sh
source /workspace/ty-env.sh
CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 --config ~/.cargo/config.toml build --locked --offline -p ty --release
cp target/release/ty ../sbase
cd ..
mkdir -p construct mixed
python probe.py >construct/test.py
python probe2.py >mixed/call.py
bash job
bash mixedcheck sbase p6
```

The job script applies the patch, rebuilds with identical release settings,
runs the semantic and IDE tests and audits the corpus. Both releases disable
LTO and incremental compilation. The latter is the release default for the
baseline and was explicitly disabled in the candidate build.
The constructor and overload probes compare output and status for 672 and
3,024 calls respectively.

One-thread audits process four separate projects simultaneously, each on its
own CPU. Four-thread checks run serially. Every native record gives exit
status, SHA256 of stdout followed by stderr and peak RSS from wait4 in KiB.
A separate logging run records file count and hash of sorted, NUL-joined
paths. Increases of at least 1.5% trigger a warmed series of ten alternating
pairs, comparing median process peak RSS.

This audit ran on a shared machine. The first 48 four-thread jobs were
started while the last two one-thread projects were still running, with
"bash early" in a separate terminal. The audit script joins the records.
There are no elapsed-time claims in this audit. The same commands and
binaries were used throughout.
