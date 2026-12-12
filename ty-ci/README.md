# Download the ty benchmark data

Join the ten pieces of the compressed tar archive and verify its SHA-256 before extraction. In a clean temporary directory run the following command with Bash.

```sh
set -eu
root=https://raw.githubusercontent.com/astral-sh/ruff-dev/charlie/ty-initial-import-order-evidence/ty-ci
for n in {00..09}
do
    curl -fsSL "$root/data.tar.xz.part.$n" -o "data.tar.xz.part.$n"
done
cat data.tar.xz.part.{00..09} >data.tar.xz
echo "9259136cca2134cae54735e25086ebd3f8f51011d7378d79f0c5d6fb8315b2e1  data.tar.xz" | sha256sum -c -
mkdir ty-benchmark
tar -xJf data.tar.xz -C ty-benchmark
cd ty-benchmark
python check_data.py
python peers.py
```

# Starting parallel checks on files with different imports

The proposed diff is `c4.patch` against [astral-sh/ruff at aa767877](https://github.com/astral-sh/ruff/commit/aa767877ceec82cce3b8359929443b0496303934). It reorders a few checks on small projects. It uses no solver or allocator changes. See `host.txt` for the hardware and binary hashes and `compiler` for the Rust compiler build. All scores are for individual projects at four threads.

## Reproduction

Use Linux, CPython 3.12.14 and uv 0.12.19. Unpack the archive into /tmp. Run in a fresh workspace with access to the public Git repositories and package indexes.

```sh
git clone https://github.com/astral-sh/ruff /workspace/ruff
cd /workspace/ruff
git checkout aa767877ceec82cce3b8359929443b0496303934
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.98.0 build --locked --release -p ty
cp target/release/ty /tmp/base
git apply /tmp/c4.patch
cargo +1.98.0 build --locked --release -p ty
cp target/release/ty /tmp/c4
bash /tmp/property.sh
export CARGO_PROFILE_DEV_DEBUG=0
cargo +1.98.0 test --locked -p ty_project --lib
cargo +1.98.0 test --locked -p ty --test cli
cd /tmp
python replay.py black httpcore aiohttp
git clone -b 26.10.1 https://github.com/psf/black /workspace/tag/black
git -C /workspace/tag/black checkout 258e7dbf348bc23cb70b8cdf693481c04634ebcc
uv venv --python 3.12.14 /workspace/tag/black/.venv
uv pip install --no-deps --python /workspace/tag/black/.venv -r tag-deps
bash run4
python table.py c4run1 c4run2 c4single1 c4single2 c4tag1 c4tag2 >summary.csv
```

`freeze` records the exact Git commits, CLI paths, Python build and dependencies of the 53 projects in the [pinned CLI benchmark manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). Airflow, boto3, cryptography, Home Assistant, Matplotlib, pandas and Pydantic are release-tag checkouts with matching distributions. Most other projects requesting installation used editable installs. The replay helper installs the frozen requirements with uv. Rebuilding source distributions may require platform-specific tools. The helper has not been tested end to end for the full corpus.

## Wall time and memory

Each batch warms both binaries, then alternates AB and BA. Each full check runs in the project root with both TY_MAX_PARALLELISM and RAYON_NUM_THREADS set. The timer surrounds launch of the fresh CLI process through wait4. The combined output is hashed after the process exits. Four-thread comparisons use CPU affinity 1–4. Single-thread comparisons use CPU 1. No build, profiler or other check runs on this runner during timing. Virtual CPUs on a shared host are a source of variability.

Each JSON line in the timing files contains a warmup pair and the measured pairs. The stored pairs always list baseline first. A record is elapsed ms, Linux peak RSS in KiB, exit code, SHA256 of full output, CPU ms, voluntary context switches and involuntary context switches. The batch reduction is 100 times one minus the median paired candidate/baseline duration ratio. The smaller batch reduction is the score. MAD is the median absolute deviation of those ratios in percentage points. The 95% interval is calculated from 2,000 bootstrap resamples of consecutive AB/BA blocks with seed zero. The summary reports median wall time and median uninstrumented process peak RSS separately for each binary. No instrumented process contributes to either measurement.

## Cross-project audit

In a fresh workspace run `python replay.py` to install all projects. Run `bash audit c4` to repeat both baseline and candidate and `python rss.py` to compare native peak RSS and validation results. Each project and thread count has a full native output hash and exit code plus a separately logged full file list hash. File list hashes use sorted, NUL-separated absolute paths. Predicted initial order is reconstructed from the checked files, so ties by size can differ from discovery order.

For the recorded audit, `bash audit4 c4` reused the unmodified baseline measurements from `audit1.c3` and `audit4.c3` made for the preceding scheduling experiment on the same runner and checkouts. It launched new native and file-list runs for C4. The four-thread checks are sequential. The one-thread audit can run up to four different projects at once. These audits are a correctness and memory screen only.

Batches c4tag1 and c4tag2 check Black 26.10.1 as an auxiliary workload (freeze-tag). This changes which of the two largest files starts first. The 53-project audit and local c4run and c4single timings use revision 6afc958c from freeze.

## Independent batches

Run `python peers.py >peers.csv` at the archive root to reproduce the wall time, uninstrumented RSS, MAD and AB/BA block bootstrap columns for each batch. The intervals use the same seed and number of resamples as table.py. They describe variability within each batch. No estimates are pooled and no runs are discarded except the predefined warmup.

| Study directory | Projects | Python | Compiler | Release LTO |
|---|---|---|---|---|
| release312 | HTTPcore | 3.12.14 | 1.98.0 | Default fat |
| release313 | HTTPcore, Black, aiohttp | 3.13.5 | 1.98.0 | Default fat |
| release100 | HTTPcore, Black, aiohttp | 3.12.14 | 1.100.0 | Default fat |
| httpcore | HTTPcore | 3.12.14 | 1.100.0 | Off |
| black | Black | 3.12.14 | 1.98.0 | Off |
| config | Black, HTTPcore | 3.12.14 | 1.100.0 | Off |
| balanced | HTTPcore and identical-binary controls | 3.12.14 | 1.100.1 | Off |
| black-py313.json | Both Black revisions | 3.13.5 | 1.98.0 | Off |
| idle | HTTPcore, Black | 3.12.14 | 1.98.0 | Default fat |
| other-black | Black | 3.12.14 | 1.100.0 | Off |
| cryptography | cryptography 46.0.5 | 3.12.14 | 1.100.0 | Off |

Each directory has a README.md, C4.md or SWAP.md with details. black-py313.json contains its driver, command, environments and raw measurements. Its `black26` entry means the 26.10.1 release. The balanced study also compares two copies of unmodified main under the name `httpcore-AA`. In that study only, warmup is repeated after switching paths at the beginning of each 20-pair block. Most studies specify the manifest paths directly. The config study supplied [src].include in ty.benchmark.toml and verified equivalence against the same paths as positional arguments. The black study redirected timed processes to /dev/null and compared complete diagnostics before timing. The release313 study compared verbose output separately. Its err file notes differences between verbose and plain invocations on both binaries. There were no baseline-to-patch mismatches.

## Auxiliary evidence

`querywait` has an independently built instrumented binary recipe and per-run totals of the duration and number of Salsa query waits. Run `python waits.py` there. See release100 for an independent worker stack profile and four-thread instruction counts. Neither contributes to wall-time or memory scores.

`python mechanism.py c4run? c4single? c4tag? >mechanism.csv` calculates median process CPU/elapsed, voluntary and involuntary context switches, and separate AB and BA estimates from the native timings. aab4.1 and aab4.2 are control batches from the wider scheduling experiment on the same runner using the unmodified binary on both sides. Repeat with `taskset -c 1-4 python b4.py 120 base httpcore` and analyze with `python table.py aab4.1 aab4.2`.

`previous` documents why the patch is limited to small projects. An earlier experiment without that limit (c3.patch) was slower on Gradio. See the Gradio comparison there and the negative control on cryptography 46.0.5 in cryptography. Neither result is used in the proposed patch's scores.

## Validation

All 53 projects matched the baseline's checked file set, exit status and complete diagnostic output at both thread counts. Counts were 40,436 files per thread count. There were no missing projects and no order-sensitive exceptions. Ray's output differs between thread counts on unmodified main. The patch reproduces each thread count's baseline output byte for byte. Run `/tmp/base check --python .venv python/ray` in the Ray checkout at TY_MAX_PARALLELISM=1 and 4 to obtain the comparison in ray_threads.diff.

The repository logs are `tests4` (93 passed), `cli4` (227 passed) and `clippy4`. Clippy finished with a workspace configuration warning about an unknown lint on 1.98. The separate `property.sh` script extracts the helpers from the tested checkout, links the same dependencies, and checks permutation, size ties, selection window and scan bounds. Both property tests passed. Run `python check_data.py` to validate coverage, primary timings and all included C4 patch hashes.

The primary correctness and memory scan uses one uninstrumented run of each executable per project and thread count. Other setup or builds could use the runner during these untimed audits. Timing batches, repeated memory measurements and controls all ran with no competing benchmark or build on the runner.

For every project whose peak RSS rose at least 1% or fell at least 2% in the single-run screen, we repeated the native comparison in two 24-pair warmed batches with alternating order. Run `bash recheck-rss` and `python table.py rss4.* >repeats.csv`. MarkItDown (+1,728 KiB / +2.37% in the audit) changed by +520 / −60 KiB (+0.71 / −0.08%) and FastAPI (+1,612 KiB / +1.58%) by +642 / −100 KiB (+0.63 / −0.10%). Neither project changed file order. All other increases in the native audit were at most 0.61%.

For the primary HTTPcore instruction comparison, unpack Valgrind 3.24.0 under /tmp/vg and run `bash c4ir`. Each full process uses four workers. Check that the Ir event total matches the profile summary and the collected instruction count, and compare SHA256 and exit status with the native run. The c4irout and *.ir.err files give the two alternating pairs. Counts rose 718,196,501 → 720,165,197 (+0.274%) and 719,382,661 → 720,072,174 (+0.096%). Both used the same builds as the primary LTO-off wall study. No instruction win was observed. The instrumented process timings and memory were excluded throughout.
