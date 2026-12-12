# Full-project ty check on Pydantic

The optimization is [2ea0977](https://github.com/astral-sh/ruff-dev/commit/2ea0977d50c014c657614a72d1c1e161cab5f2c6), with a benchmark in [1cf3767](https://github.com/astral-sh/ruff-dev/commit/1cf376779156f81e7c4f02082be4a3d19108b324). Baseline [aa767877](https://github.com/astral-sh/ruff/commit/aa767877ceec82cce3b8359929443b0496303934). This directory contains benchmark evidence only.

## Reproduce the primary result

Use a disposable runner and checkout. Each entry in [projects.json](projects.json)
has the GitHub repository, SHA, check paths and exact uv freeze, including local
source installs. The freeze was verified against the installed CPython 3.12.14 environments
with uv 0.12.19. The 53-project manifest is
[install_envs.json](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json).
The primary runner used Linux x86-64, Xeon Platinum 8573C, four CPU quota,
Rust 1.100.0 (0ef1bc386), LLVM 23.1.5, Cargo.lock, release with LTO disabled.
The architecture change does not touch the allocator.

```bash
# Copy this evidence directory into a fresh /tmp/safe.
cd /tmp
git init pydantic && cd pydantic
git fetch --depth=1 https://github.com/pydantic/pydantic fbe42e12864312cf95ffb1592f943d1778306e4d
git checkout FETCH_HEAD
uv --no-config venv --python 3.12.14 .venv
python -c 'import json; print(json.load(open("/tmp/safe/projects.json"))["pydantic"]["freeze"])' > /tmp/frozen.txt
uv --no-config pip install --python .venv/bin/python --no-deps -r /tmp/frozen.txt
uv --no-config pip freeze --python .venv/bin/python

# From a clean astral-sh/ruff-dev checkout
cd /path/to/ruff
git checkout aa767877ceec82cce3b8359929443b0496303934
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.100.0 build --release --locked -p ty
cp target/release/ty /tmp/base
# Apply the diff to keep the same Git metadata in both builds.
git diff HEAD 1cf376779156f81e7c4f02082be4a3d19108b324 | git apply
cargo +1.100.0 build --release --locked -p ty
cp target/release/ty /tmp/safe/ty
cargo +1.100.0 test --release --locked -p ty_python_semantic --lib --test mdtest
CARGO_PROFILE_BENCH_LTO=off cargo +1.100.0 bench --locked -p ruff_benchmark --bench ty --no-default-features --features ty_instrumented -- recursive_tagged_schema_copy --test

# Run after all builds and tests finish
cd /tmp/safe
python measure.py files pydantic
PAIRS=16 python measure.py wall pydantic >batch16
PAIRS=48 python measure.py wall pydantic >batch48
python measure.py native pydantic

# Extract Debian Valgrind 3.24.0 under /tmp/vg, or change the paths in measure.py.
export VALGRIND_LIB=/tmp/vg/usr/libexec/valgrind
as loop.s -o loop.o && ld loop.o -o loop
/tmp/vg/usr/bin/valgrind --tool=cachegrind ./loop
python measure.py ir pydantic
COUNT_THREADS=4 python measure.py ir pydantic
```

Setup instructions describe how to recreate the already installed environments.
The freeze and SHAs were checked locally. Reinstalling the Pydantic freeze
into a new virtualenv from the local package cache reproduced the full
diagnostics with only the virtualenv path changed. In every measured pair
both binaries used the same environment and required identical raw output.
The release binaries were compared byte-for-byte before and after replacing
`len() == 0` with `is_empty()` and adding the Criterion benchmark. SHA-256
was c2903ef4c91a2385200654f175c51d9b6737d03c7e58b78ecd670504cfce339e
for the baseline and 52306769cbb13211e142c920cb0e8d3e9def3793baab7aac8b895e7344c4cb4c
for the candidate, including a fresh relink after building an instrumented version.

## Inspect the results

`python sum.py native.csv` and `python sum.py independent.csv` reproduce
the paired reductions, variability and absolute and relative changes in
median peak memory. A positive reduction means less wall time. The score is
the smaller reduction across batches. MAD is the median absolute deviation
of paired ratios, in percentage points. No nonnegative-index pairs were dropped.

- [Primary native rows](native.csv), [16-pair summaries](score.csv) and
  [48-pair summaries](score48.csv) give warmed, alternating pairs. The process
  order is in first. CPU affinity was 3 at one thread and 1–4 at four. Worker
  counts and the starting order reverse in batch two. Negative indices are warmups.
  The clock covers process creation through exit. Linux wait4 reported peak RSS.
- [Memory screen](mem.csv) gives median and worst peak RSS by project.
  The four-pair screen is too small for timing claims. [negative.csv](negative.csv)
  follows up the two largest apparent regressions with 24 pairs in each batch.
- [Primary instruction counts](ir.jsonl) come from whole-process Cachegrind Ir.
  Valgrind serializes guest threads. The calibration loop returned 2,000,004.
- [Independent rows](independent.csv) and [summaries](summary-independent.csv)
  contain separate measurements. Studies 12 and 48 used Rust 1.100, LTO off,
  the 55-file project, an absolute virtualenv path and --color never.
  Studies dev and release used Rust 1.98, LTO off, 32 pairs per batch on the
  55-file and 106-file checkouts respectively. LTOtagged and LTOsham used
  Rust 1.98 with default release LTO, balanced executable placement, on 106 files.
  LTOsham used two copies of unmodified main. The 106-file revision is
  1642a816171707dd8c58da6fff8061a59348402c, Pydantic 2.14.4/core 2.50.5.
  The other three Pydantic package pins and Python version are identical.

The replay script reports elapsed nanoseconds, peak KiB and process CPU seconds
on native checks. ir reports raw Ir. The script validates exit code and both
complete output streams for every ordinary run. The files pass compares sorted
checked names from -vv. For explanatory profiles use --tool=callgrind on the
same complete checks. Counts for different inclusive call edges can overlap.

## Audit the skipped work

In a separate candidate checkout run `python /tmp/safe/shadow.py` from
the repository root. Use a **fresh CARGO_TARGET_DIR** to build a separate
validation-only CLI. Repeat the full Pydantic check at both worker counts.
Filter PROOF lines in stderr with grep, sort and uniq -c. See [proof.txt](proof.txt)
for the identical 1T/4T count summary. The fields are frequency, PROOF,
union width, first conflict index starting at zero, call success, assignability
to the target, and the number of plain dictionary results. The script finishes
all elements and asserts that the complete successful call fails to match
the required target. Exit, stdout and remaining stderr matched main.

Never use this build for timings, memory or calibrated counts. Reusing a target
directory across checkouts can leave stale instrumented dependencies.

Local coverage and missing names appear in [local-coverage.txt](local-coverage.txt). [local-hashes.txt](local-hashes.txt) records SHA-256 of the status and complete output and of the sorted inventories. [Independent instruction counts](ir-independent.csv) used calibrated whole-process Cachegrind.

### Full-corpus validity and peak memory

An independent run compared both worker counts on all **53 / 53 projects, 40,436 files** in the [frozen corpus](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md). All 106 inventories, exit codes and full diagnostic streams matched. No workloads are missing. The scored 55-file Pydantic checkout is an additional revision. Neither corpus coverage nor peak-memory measurements imply a suite timing score.

The corpus RSS table compares a fresh uninstrumented process with a stored main sample from the same runner. The largest initial increase at one thread was Typer, +1,032 KiB (+1.35%). At four threads it was Requests, +540 KiB (+0.81%). Three fresh pairs reduced those estimates to +148 KiB (+0.19%) and −204 KiB (−0.30%). Pydantic was down 1,796 KiB (−1.39%) at one thread and 980 KiB (−0.72%) at four. No sustained multi-percent increase was observed. The change retains no additional per-project data.

[All 106 native peak deltas and validity results](audit2.csv).
To recover immutable SHAs, paths, Python packages and invocation details for
the full corpus, follow the linked README, substituting the pinned commit
ba2446ce4dfd29149e4e7ec93e59d1920f212226 for its branch in the download URL.
Use the enclosed freeze file. Do not apply the source changes from that archive.
Both runs here use aa767877 and this PR, Rust 1.98.0 with locked release
and LTO off, CPython 3.12.14 and uv 0.12.19.
