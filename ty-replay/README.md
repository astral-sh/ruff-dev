# Independent FastAPI checks

FastAPI at four threads improved across all native comparisons. None reached the 5% threshold on this runner. The import rule scored 4.39% with default release and 3.97% with balanced placement. With LTO off it scored 2.77%, compared with 2.56% for #106 interleaved on this runner. The revised rule used less peak memory than #106 in that comparison.

The bounded import rule keeps routing.py first and promotes encoders.py,
telemetry/_api.py and dependencies/utils.py. All three are imported by
routing.py. Draft #106 instead starts dependencies/utils.py, telemetry/_asgi.py
and telemetry/_runtime.py. These are competing changes to the same initial
file order. Neither touches the allocator or the constraint solver.

The paired results below are for FastAPI db70c3c on Linux x86-64,
Intel Xeon Platinum 8573C, on a shared VM with five visible CPUs and a
four-CPU quota. The reference commit of astral-sh/ruff is
aa767877ceec82cce3b8359929443b0496303934. No other job used the VM during
timing. Both candidates passed 91 tests of ty_project. Each measurement
checked the same 54 files, exit status and entire stdout and stderr.
See audit13.jsonl for additional 1- and 4-thread native peak RSS and
diagnostic checks for 483 files across all 13 projects where the bounded
import rule could trigger at four threads. This page covers FastAPI. [Additional screens](peers.md) report timings and regressions on all twelve other projects affected at four threads. No corpus-wide effect is inferred.

Use the [Python environment, source and dependencies freeze](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md).
Python 3.12.14, uv 0.12.19 and Rust 1.98.0 88d9e12ae. The Python helper
verifies the recorded project SHA and installed distribution list.
Set up the freeze at /tmp/freeze and the checkout under
/workspace/proj/fastapi. The CLI is a fresh foreground process run from
that checkout as `/workspace/ty check --python .venv fastapi`.
Set TY_MAX_PARALLELISM and RAYON_NUM_THREADS to 1 or 4. CPU affinity is
2 for single-thread and 1–4 for four-thread runs. The executable path
is a hardlink to the relevant binary. The underlying inodes differ.

Build unmodified main and each patch separately with
`cargo +1.98.0 build --release --locked -p ty`. With
`CARGO_PROFILE_RELEASE_LTO=off` copy target/release/ty to /workspace as
base, bundled or await. The await patch is the actual diff of #106 at
ed96079c899bec438257b9110a956969b743de5e.
Without the override, save the two executables as basefat and bundledfat.
Tests used `CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 test --release --locked -p ty_project --lib`.
From /workspace run

```sh
export UV_NO_CONFIG=1 UV_CACHE_DIR=/tmp/uv
python interleaved.py bundled,await 20 128 fastapi >more.jsonl
grep -F '{"candidate": "await"' more.jsonl >await.jsonl
grep -F '{"candidate": "bundled"' more.jsonl >bundled.jsonl
python measure_fat.py bundledfat 24 160 fastapi >bundledfat.jsonl
for file in bundled await bundledfat
do
    python summary.py <"$file.jsonl" >"$file.csv"
    python ci.py <"$file.jsonl" >"$file.ci"
done
```

Each batch starts with checked-file logging and three native warmups per
binary. Every pair is stored as main then candidate. Execution order
alternates, starting with main in batch 1 and candidate in batch 2.
The LTO-off test also interleaves its two comparisons, switching which
pair runs first every other block. Each record stores wall ns, native
peak RSS KiB from wait4, voluntary and involuntary switches and CPU
seconds. Time covers Popen to process exit. Output digesting, setup and
build are excluded. The score is the lesser of the two median paired
reductions. Variability is the median absolute deviation of the paired
ratios in percentage points. Peak changes compare batch medians.
The ci files give descriptive 95% intervals from 2000 adjacent-pair
bootstrap samples. VM contention and binary layout may contribute.
Neither patch changes scheduling in the one-thread control.

For the affected-project validation put another copy of the freeze in
`/workspace/orig/freeze`. The [per-project memory table](peak.md)
reports absolute and relative changes. This auxiliary audit has one
uninstrumented run per arm and is correspondingly noisier. For example,
FastAPI shows +1.49% in that audit, above both LTO-off batch medians.

```sh
python audit.py bundled fastapi aiohttp black httpcore requests boto3 typer jinja uvicorn markitdown flask httpx wheel >audit13.jsonl
```

Use a clean scratch directory for all scripts. They create a hardlink at
/workspace/ty and overwrite it during benchmarking. For instruction
counting, extract the Debian 3.24.0-3 Valgrind amd64 package at /tmp/vg.
To verify the instruction counter run

```sh
gcc -nostdlib -static loop.s -o loop
VALGRIND_LIB=/tmp/vg/usr/libexec/valgrind /tmp/vg/usr/bin/valgrind --tool=cachegrind --cachegrind-out-file=calibration.out ./loop
```
The other 40 projects are ComfyUI, airflow, ansible, botocore, celery, core, cryptography, dask, django, gradio, langchain, langflow, luigi, manim, matplotlib, networkx, numpy, open-webui, openai-python, pandas, prefect, pydantic, pytest, ray, rich, salt, scikit-learn, scipy, scrapy, sentry-python, setuptools, sqlalchemy, starlette, streamlit, sympy, tensorflow, transformers, trio, urllib3, yt-dlp.

| Data | Project | Threads | Pairs per batch | Wall reductions (%) | Score (%) | MAD (pp) | Median peak change (KiB) | Peak change (%) |
|---|---|---:|---:|---|---:|---|---|---|
 | bundled | fastapi | 1 | 20 | -1.253 / -2.094 | -2.094 | 9.056 / 2.76 | 16.0 / 44.0 | 0.017 / 0.046 |
 | bundled | fastapi | 4 | 128 | 2.771 / 3.435 | 2.771 | 3.309 / 3.018 | 62.0 / 270.0 | 0.061 / 0.264 |
 | await | fastapi | 1 | 20 | -0.497 / 1.007 | -0.497 | 6.917 / 6.627 | 12.0 / 34.0 | 0.013 / 0.035 |
 | await | fastapi | 4 | 128 | 2.555 / 3.894 | 2.555 | 3.856 / 3.35 | 1038.0 / 1156.0 | 1.015 / 1.129 |
 | bundledfat | fastapi | 1 | 24 | -1.349 / -0.317 | -1.349 | 5.228 / 3.098 | 78.0 / 84.0 | 0.081 / 0.087 |
 | bundledfat | fastapi | 4 | 160 | 4.55 / 4.391 | 4.391 | 3.841 / 3.878 | 252.0 / 318.0 | 0.246 / 0.31 |

The batch scores above use native timings only. For separate paired four-thread instruction counts, Cachegrind 3.24.0 collected all user instructions with cache and branch simulation disabled. The calibration loop gave exactly 2,000,004 instructions. Raw counts in .ir files are in ABBA order. Run python ir.py bundled fastapi or python irfat.py bundledfat fastapi. Valgrind serializes the threads.

Paired instruction reductions for bundled were -0.868% and -0.157%.

Paired instruction reductions for await were 0.071% and -0.035%.

Paired instruction reductions for bundledfat were -0.042% and -0.153%.

## Balanced executable placement

With default release, the 160-pair FastAPI medians differed by more than two points depending on which executable ran first. We specified one longer follow-up. Every 16 pairs cross.py swaps the bytes of the binaries between the same two inodes and runs two new warmups per binary. All other settings are unchanged. Use a clean workspace without files named replica0 and replica1. Run the following commands.

```sh
python cross.py bundledfat 32 320 fastapi >cross.jsonl
python summary.py <cross.jsonl >cross.csv
python stratum.py <cross.jsonl
```

| Data | Project | Threads | Pairs per batch | Wall reductions (%) | Score (%) | MAD (pp) | Median peak change (KiB) | Peak change (%) |
|---|---|---:|---:|---|---:|---|---|---|
 | cross | fastapi | 1 | 32 | -0.329 / 0.293 | -0.329 | 4.184 / 4.843 | 80.0 / 104.0 | 0.083 / 0.108 |
 | cross | fastapi | 4 | 320 | 4.296 / 3.969 | 3.969 | 3.374 / 3.549 | 214.0 / 222.0 | 0.208 / 0.216 |

Medians by execution order and inode plus the descriptive 95% interval from 4000 resamples of ten 32-pair blocks per batch follow.

```text
batch 1 95% interval, preserving crossover blocks 3.904808079398303 4.961935466588441
AB main loaded from slot 0 n 80 2.916
AB main loaded from slot 1 n 80 5.563
BA main loaded from slot 0 n 80 4.933
BA main loaded from slot 1 n 80 4.045
batch 2 95% interval, preserving crossover blocks 3.7067996499110247 4.898180942918328
AB main loaded from slot 0 n 80 3.921
AB main loaded from slot 1 n 80 3.947
BA main loaded from slot 0 n 80 3.624
BA main loaded from slot 1 n 80 5.6
```

## Auxiliary check

An additional binary using LTO off reads a switch to control the import heuristic. Both arms here use the identical binary and relative code placement. The arm with the hint disabled is modified from main, so this check is excluded from the grader. Build switch.diff with the LTO-off profile as above. Save it as /workspace/switch and run python switch.py switch 16 128 fastapi.

Batch 1 at 1 thread changed median paired time by +0.27% with MAD 10.678 pp.

Batch 1 at 4 threads changed median paired time by -3.67% with MAD 3.148 pp.

Batch 2 at 4 threads changed median paired time by -2.74% with MAD 3.563 pp.

Batch 2 at 1 thread changed median paired time by -1.02% with MAD 6.856 pp.
