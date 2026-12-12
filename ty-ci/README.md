Download [module-bindings.tar.xz](module-bindings.tar.xz) and [SHA256SUMS](SHA256SUMS). Verify the hash before extraction. In an empty directory, these commands recompute the reported estimates from the archived data.

```sh
sha256sum -c SHA256SUMS
tar -xf module-bindings.tar.xz
python verifyd.py
cd ind
python validator.py all
```

# Early module bindings in parallel ty checks

These are fresh full-project CLI checks using the [manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json) and frozen workloads from [the import scheduling study](https://github.com/astral-sh/ruff-dev/tree/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci). The workloads selected have install enabled or dependencies. The reference is [aa767877](https://github.com/astral-sh/ruff/commit/aa767877ceec82cce3b8359929443b0496303934). The proposed patch has no allocator or solver changes. All comparisons use the same compiler and settings for both binaries.

## Reading the data

- `memory.csv` reports uninstrumented Linux process peak RSS per project and thread count in KiB, absolute and percentage change, and checked files. For 4 threads on the 21 smaller projects, the reported peaks are medians over 20 measured pairs. Others are one-off runs. Audit-only checks can overlap compilation, other audits and instruction counts. No timing claim uses those runs.
- `times.csv` gives each batch with median durations, paired percentage reductions (negative is slower), median absolute deviation in percentage points, peak RSS, CPU and voluntary context switches. `intervals` gives file, project, threads, pair count, gain, 95% percentile interval, gain when baseline was first and gain when patch was first. Intervals resample contiguous AB/BA blocks 2,000 times, seed 0. They describe within-batch variation only. A workload score is the smaller of its two batch reductions.
- Raw files ending in 1 or 2 are separate batches. Prefix d is the screen, dd and ds the longer four- and one-thread comparisons, p and ps the independent import scheduler checks, pc the longer HTTPcore serial controls, f and fs the default release checks. Each pair always stores baseline first even for BA executions. Fields are elapsed ms, peak RSS KiB, exit, SHA-256 of combined output, CPU ms, voluntary and involuntary context switches. Exclude the warmup pair. Timings include launch through wait4 on the same runner, with no concurrent build, profiling or other check. Shared-host variation remains considerable.
- vnow, dv, pv and fv are separate file-list checks. midv, sm1, lv and lv1 give native correctness and memory plus separate file-list checks. Compare SHA-256 of sorted paths separated by NUL. The commands and package versions are in freeze. Entries come from git rev-parse, Python -VV and uv pip freeze. Freeze matched ba2446ce on all 53 workloads.
- `icsummary` gives binary, workload, workers, two percentage reductions and four instruction counts in ABBA order. Cachegrind serializes the workers and can change scheduling. A static loop calibrates its counter. Wall timings and memory never come from these runs.
- `ind` has the separate Black and aiohttp comparison, including a native baseline, the import scheduler and the binding scheduler. See README.study for arm numbers and a description of separate control runs. Compare the native arms only.

## Reproduction

Use an empty Linux workspace and /tmp. Extract the study files in /tmp. Use CPython 3.12.14, uv, GCC and Rust 1.98.0. Host details are in hostd. Project sources must be in /workspace/proj for the same editable installs and absolute file paths.

```sh
cd /tmp
python replay.py
UV_NO_CONFIG=1 python b4.py freeze _ $(ls /workspace/proj) >fresh
cmp freeze fresh
touch installed screen-ready cli-tested
git clone https://github.com/astral-sh/ruff /workspace/ty
cd /workspace/ty
git switch --detach aa767877ceec82cce3b8359929443b0496303934
export CARGO_PROFILE_RELEASE_LTO=off
build() {
 cargo +1.98.0 build --locked --release -p ty
 cp target/release/ty /tmp/"$1"
}
build base
git apply /tmp/defs.patch
build defs
cargo +1.98.0 test --release --locked -p ty_project --lib
git apply -R /tmp/defs.patch
git apply /tmp/c4.patch
build peer
git apply -R /tmp/c4.patch
git apply /tmp/reviewed.patch
build reviewed
cargo +1.98.0 test --release --locked -p ty_project --lib
cargo +1.98.0 test --release --locked -p ty --test cli
unset CARGO_PROFILE_RELEASE_LTO
build fatdefs
git apply -R /tmp/reviewed.patch
build fatbase
cd /tmp
python compare.py
```

defs.patch is the first PR commit. reviewed.patch is the complete PR, which moves the two helpers and adds tests. The LTO-off release executables here differed only in their build IDs and five source line numbers, recorded in eq.txt. The whole corpus audit uses defs.patch. c4.patch is the alternative in [ruff-dev #99](https://github.com/astral-sh/ruff-dev/pull/99).

Repeat each of the following in two separate batches on an otherwise idle runner. Reverse the workload order only on the second short screen. Use equivalent CPUs if 0–3 are unavailable.

```sh
cd /tmp
top="aiohttp pydantic urllib3 black httpx boto3"
T=4 taskset -c 0-3 python benchcopy.py 10 defs $(cat small)
T=4 taskset -c 0-3 python benchcopy.py 72 defs $top
T=1 taskset -c 0 python benchcopy.py 16 defs $top
T=4 taskset -c 0-3 python benchcopy.py 96 peer black httpcore
T=1 taskset -c 0-3 python benchcopy.py 12 peer black httpcore
T=1 taskset -c 0-3 python benchcopy.py 64 peer httpcore
T=4 taskset -c 0-3 python fat.py 96 fatdefs aiohttp black pydantic
T=1 taskset -c 0-3 python fat.py 12 fatdefs aiohttp black pydantic
```

For a fresh standalone correctness and memory audit, run `CHECK_THREADS="1 4" python corpdefs.py defs`. Run `python fat.py verify fatdefs aiohttp black pydantic` on the default builds. To repeat the instruction comparisons, unpack Debian's valgrind 3.24.0-3 package into /tmp/vg and run the following.

```sh
bash testvg.sh
T=4 python single.py defs aiohttp pydantic urllib3 black httpx boto3
T=4 python single.py peer black httpcore
T=1 python single.py peer httpcore
```

Recompute the submitted data without building anything.

```sh
python verifyd.py
python make_all.py sm1 midv lv lv1 >memory-check.csv
python reports.py d[12] dd[12] ds[12] p[12] ps[12] pc[12] f[12] fs[12] >times-check.csv
python ci.py d[12] dd[12] ds[12] p[12] ps[12] pc[12] f[12] fs[12] >intervals-check
python icreport.py iearly ip ics id
cd ind
python report.py b1 b2
python trireport.py m1 m2
python follow_report.py f1 f2
python validator.py all
```
