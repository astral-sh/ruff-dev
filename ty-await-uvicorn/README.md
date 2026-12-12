# FastAPI and Uvicorn at four threads

Independent ty-ci-v1 replay of [draft #106](https://github.com/astral-sh/ruff-dev/pull/106), revision ed96079c899bec438257b9110a956969b743de5e applied to astral-sh/ruff aa767877ceec82cce3b8359929443b0496303934. Only FastAPI qualifies here. See [the two batch estimates](await106.summary). No suite-wide estimate. [Omitted projects](await106.missing).

| Project | Threads | Pairs/batch | Score (%) | Batch reductions (%) | Change in median peak RSS (KiB) | Change (%) |
| --- | --- | --- | --- | --- | --- | --- |
| FastAPI | 4 | 48 | 5.68 | 5.68 / 6.58 | +1,268 / +1,236 | +1.24 / +1.21 |
| FastAPI | 1 | 16 | 0.69 | 4.72 / 0.69 | +60 / −50 | +0.06 / −0.05 |
| Uvicorn | 4 | 120 | −6.40 | −3.73 / −6.40 | +44 / +128 | +0.06 / +0.18 |
| Uvicorn | 1 | 16 | −3.47 | 2.14 / −3.47 | +154 / +102 | +0.24 / +0.16 |

Both projects had fewer voluntary context switches. On Uvicorn, median cores used fell from 3.07 / 3.03 to 2.92. On FastAPI, they rose from 3.21 / 3.20 to 3.44 / 3.42. Switch counts alone are a poor predictor of wall time. The one-thread path bypasses this schedule. Serial variation can reflect noise or changes in binary layout.

## Reproducing the comparison

Use a four-vCPU Linux VM. See [host](host) for hardware and tool versions. Copy this directory to /workspace/entropy. Check out the two [manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json) projects into /workspace/proj/{fastapi,uvicorn} at the SHAs in [freeze](freeze). Create CPython 3.12.14 virtual environments at .venv and install the corresponding listed versions. Freeze includes the check commands. Clone the pinned Ruff revision into /workspace/ruff. Set up the locked Cargo dependencies and Rust 1.98.0. No allocator changes.

```bash
cd /workspace/ruff
export CARGO_PROFILE_RELEASE_LTO=off
build () {
    cargo +1.98.0 build --locked --release --offline -p ty
    cp target/release/ty /tmp/"$1"
    cargo +1.98.0 test --locked --release --offline --lib -p ty_project
}
build rbase
git apply ../entropy/await106.diff
build await106
cd ..
python entropy/run.py verify await106 uvicorn fastapi > entropy/await106.verify
for batch in 1 2; do
    N1=16 python entropy/run.py 120 await106 uvicorn > entropy/await106.$batch
    N1=16 python entropy/run.py 48 await106 fastapi >> entropy/await106.$batch
done
python entropy/summary await106
python entropy/ci entropy/await106.{1,2}
```

90 main and 91 patched project library tests passed. [Verification](await106.verify) includes sorted file-path hashes, exit status and full stdout hashes. All 54 FastAPI and 45 Uvicorn files matched, as did diagnostics and statuses in every process. Native stderr was empty. A rebuild after reversing the patch was byte-identical to the cached baseline. [Binary and patch hashes](await106.hash). The published script reads the same check paths from freeze directly.

[Batch 1](await106.1) and [batch 2](await106.2) store native pairs in main, candidate order, alternating execution order after warmup. Per process fields are wall milliseconds, peak RSS in KiB, status, full stdout SHA256, CPU milliseconds, voluntary switches and involuntary switches. The runner pins to CPUs 0 through T−1 and sets TY_MAX_PARALLELISM and RAYON_NUM_THREADS. Timing includes process launch and file-backed output. No sorting or filtering of diagnostics or timing outliers.

The [summary](await106.summary) reports median paired reductions, absolute deviation from median paired ratio in percentage points and native median process peaks. Score is the smaller reduction. [Additional estimates](await106.ci) list the batch, project, threads, reduction, 95% interval endpoints from 4,000 bootstrap resamples of ABBA blocks, reduction by execution order, median CPU/wall ratio and voluntary switches for each binary, and VM steal percentage for the selected CPUs.

## Supplemental four-thread samples

The guest exposes CPUs 0–4 and limits the cgroup to four CPUs of execution. The timed runs above pin CPUs 0 through T−1. In a **separate** run after timing, a sampler on CPU 4 read non-main, non-ctrl-c thread states from Linux /proc every 2–5 ms. Exclude one warmup pair, retain 80 alternating pairs. Weight by midpoint intervals within each quarter of process lifetime. Runnable means running or waiting for CPU. Startup includes short-lived helper threads, and 339 of 19,691 snapshots had more than four threads. None had more than four runnable. Sampling can affect the check and equal time fractions may cover different work. This cannot identify a particular blocked query.

```bash
cd /workspace
python entropy/sample.py > entropy/states
python entropy/sample-summary
# To recalculate from the archived observations
gzip -dc entropy/states.gz > entropy/states
python entropy/sample-summary
```

[Results](workers) list project, quarter, mean runnable threads on main and patch, paired change and 95% ABBA block bootstrap interval. The change is largest early on both projects. Uvicorn lost 0.34 runnable threads in the first quarter [−0.45, −0.23] and 0.16 in the next quarter [−0.30, −0.02]. FastAPI gained 0.52 [0.43, 0.61] and 0.31 [0.22, 0.42]. Both last-quarter intervals include zero. The sampler verifies status 1 and the baseline diagnostic hash in every process.

[Full-process 4T counts](await106.counts) and [percentage reductions](await106.ir) are supplemental. Run `TY_MAX_PARALLELISM=4 RAYON_NUM_THREADS=4 valgrind --tool=cachegrind --cache-sim=no --branch-sim=no --cachegrind-out-file=/tmp/cg --log-file=/tmp/log /tmp/rbase check --python .venv fastapi` from the FastAPI checkout and likewise for await106 and Uvicorn. Order main, patched, patched, main. The two projects ran independently, each on a dedicated core, with guest workers serialized by Valgrind 3.24.0. Calibration used static programs with a two-instruction loop and four setup/exit instructions, expecting exactly 20,004 and 40,004 Ir. Outputs and exits matched. Both used slightly more instructions, under 0.1% in all pairs. These counts and the sampled runs do not contribute to either the wall-time scores or peak RSS figures.
