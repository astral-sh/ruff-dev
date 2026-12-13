# Avoiding dictionary key bindings in files without potential readers

This branch stores measurements for [the implementation](https://github.com/astral-sh/ruff-dev/commit/9d9685db8fac6994c349a011762878eb7943333d). The release builds use Rust 1.98.0 with LTO off. The patch applies to unmodified Ruff at `91da9cefa4ea5c9582a03ee75846139db9425e34`.

## Independent reproduction

Download [ind.tgz](ind.tgz) and unpack it in /tmp. The archive contains independent timings, RSS, output hashes, file checks, compiler, environment and scripts. Generate the patch in a clone of astral-sh/ruff-dev and confirm the hash.

```sh
git fetch origin charlie/ty-unused-dictionary-bindings
git diff --abbrev=10 91da9cefa4ea5c9582a03ee75846139db9425e34 9d9685db8fac6994c349a011762878eb7943333d >/tmp/phone.patch
sha256sum /tmp/phone.patch
# 18f865f12f6d4fe59e7a6ed7a2a40a6459df32102298c55b3be586ae6e647924
cd /tmp
echo "acd7c85f950e903b07166c8b67502337725950f62041d3b833378f36c852cca5  ind.tgz" | sha256sum -c -
tar xzf ind.tgz
```

Follow the instructions in `repro/README.md`. On the supplemental phonenumbers v9.0.45 check, both batches agree on a reduction of at least 15.33% at one thread and 13.00% at four. See [independent.csv](independent.csv) for variability, wall time and native peak memory.

## Full manifest audit and local reproduction

[Native RSS and validity](rss.csv) reports every project at both thread counts. Each audit row uses one native peak per binary. [Paired timings](timings.csv) gives batch medians, percentage reduction, median absolute deviation of paired ratios in percentage points, native peak memory and a match check for every pair including warmups. The raw records and runnable scripts are in [audit.tgz](audit.tgz).

Both runners used identical binaries, verified by SHA-256. Each project was checked on the same VM for both binaries. The 53 workloads match the previous [freeze](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md) byte for byte with SHA-256 `f802160cf1810ea34a41de815df17b68bc730dc92d29429ab67e39e81368b103`. The appended project is supplemental. No projects are missing.

Unpack audit.tgz in /workspace. Use the same Rust commands as for the independent check. The local builds also set `CARGO_TARGET_DIR=/workspace/target` and used `--offline` after populating the Cargo cache. Copy binaries from that directory if using it. The local confirmation and Rich screen ran without concurrent work in the VM. Shared-host contention can contribute to variability.

```sh
cd /workspace
echo "65d18ec3bda2f7ce49e9824a6da4004b0561ae68016e225c6103e225b1e45761  audit.tgz" | sha256sum -c -
tar xzf audit.tgz
cp manifest-extra /tmp/manifest
cat freeze freeze-extra >/tmp/freeze
python replay.py
UV_NO_CONFIG=1 python bench.py freeze _ $(ls proj | grep -v python-phonenumbers) >actual
cmp freeze actual
python census.py proj/rich/rich proj/python-phonenumbers/python/phonenumbers
python audit.py keys python-phonenumbers >audit-extra
python auditall.py 1 >audit
python auditall.py 4 >>audit
```

The scripts reuse the earlier harness. The first audit runs up to three different single-thread checks concurrently. Four-thread checks run sequentially. One-thread ComfyUI was also checked locally before the split. Follow large/README.md for the ten projects covered by the independent runner or drop the single-project exclusion line from audit.py to run all 53 locally. Full stdout followed by stderr and sorted debug-logged paths have separate SHA-256 hashes. The manifest audit pays no attention to timing.

```sh
python merge.py >merged
python mem.py merged audit-extra >rss.csv
for i in 1 2; do
  taskset -c 1-4 python bench.py 10 keys rich >rich$i
done
bash rich-ic >rich-instructions
for i in 1 2; do
  taskset -c 1-4 python bench.py 10 keys python-phonenumbers >batch$i
done
python summarize.py rich1 rich2 batch1 batch2 ind-rich/rich-t1 ind-rich/rich-t2 >timings.csv
```

rich-ic uses Valgrind 3.24.0, unpacked under /tmp/v from the Debian amd64 package, to count Callgrind Ir across a complete one-thread check in AB then BA order. The independent Rich runs under ind-rich used 24 pairs per native batch and the same instruction protocol. Instruction results are separate from wall scores.

For a separate mechanism check, run the following in the supplemental checkout. Reporting disables input freezing. These processes supply no timings or native RSS. The independent check counted 871,678 definitions on main and 59,102 with the patch, matching the 812,576 keys counted by census.py.

```sh
for b in /tmp/base /tmp/keys; do
  TY_MEMORY_REPORT=full TY_LOG=error TY_MAX_PARALLELISM=1 RAYON_NUM_THREADS=1 \
    "$b" check --python .venv python/phonenumbers
done
```

Test commands and summaries are in testkeys and tests.txt. Use the configured Cargo mirror without --offline if dependencies are missing. There were no behavior exceptions. The sole thread-count difference in the frozen corpus is Ray. Both binaries reproduced the same output for each thread count. The diff is in large/ray-between-thread-counts.diff.

