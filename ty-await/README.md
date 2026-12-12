# Reproduce parallel await priority

## Data

In this directory run `python scores.py` to recompute paired percentages, variability and peak memory from the 6,820 rows in pairs-*.csv. AB means baseline first, BA means candidate first. Warmups are excluded. The score for each project and thread count is the smaller reduction across the two batches. These rows report fresh process wall milliseconds, peak RSS in KiB from Linux wait4, CPU milliseconds and voluntary and involuntary switches. Peak RSS comes exclusively from uninstrumented processes. Compare scores.csv and results.csv. The latter includes local process medians and 95% bootstrap intervals on two-pair AB/BA blocks. See peakTails.csv for local maxima and 95th percentiles.

- fat1.* and fat4.* are the local default release comparisons on FastAPI. controls.* are additional default four-thread measurements. controls1.* are one-thread controls on Gradio and HTTPcore.
- peer-gradio and peer-httpcore are additional independent default comparisons. They use the same runner as peer-confirm and the same exact project environments. Both complete native streams for both binaries matched the local status and hashes. Gradio used 48 pairs at four threads and 10 at one thread. HTTPcore used 400 pairs at four threads and 24 at one thread.
- peer-stock and peer-confirm are independent default-profile FastAPI batches using Rust 1.100.1, including the initial miss and the 640-pair confirmation. peer98-adj and peer98-large are separate 128- and 640-pair FastAPI studies using Rust 1.98.0 with LTO disabled. All used byte-identical async.patch and the same project freeze.
- a* and confirma* are local measurements with LTO disabled. async-trip and g-trip compare the two proposed schedulers against the same baseline in warmed alternating triples. In each triple both candidates alternate order with baseline and have the same number of adjacent comparisons over four rounds.
- The [third independent study](https://github.com/astral-sh/ruff-dev/tree/b6969d9f08b695c8585f809776ce5e94c0cbe7e5/ty-ci) includes another 640-pair run and the repeated-assignment alternative. The [instance-write alternative](https://github.com/astral-sh/ruff-dev/tree/1abd2bf153cb43a411e19f195296d81473e88095/ty-ci) has independent tests and measurements.

## Commands

Use a fresh Linux workspace, CPython 3.12.14, uv 0.12.19 and Rust 1.100.1. Copy this directory's contents into /tmp. `freeze` records all 53 project commits, Python builds, dependencies and CLI check paths. It selects install=true or nonempty dependencies from [the CLI manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). Freeze, replay.py and the original timing harness are from [the import scheduler study](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md). I verified the manifest and replayed and compared every environment. Some distributions require build tools.

```sh
git clone https://github.com/astral-sh/ruff /workspace/ruff
cd /workspace/ruff
git checkout aa767877ceec82cce3b8359929443b0496303934
cargo +1.100.1 build --release --locked -p ty
cp target/release/ty /tmp/fbase
git apply /tmp/async.patch
cargo +1.100.1 build --release --locked -p ty
cp target/release/ty /tmp/fasync
cd /tmp
UV_NO_CONFIG=1 python replay.py fastapi
python fbench.py verify fasync fastapi
for i in 1 2
do
    taskset -c 1-4 python fb4.py 160 fasync fastapi >fat4.$i
    taskset -c 1 python fb1.py 12 fasync fastapi >fat1.$i
done
python table.py fat[14].[12]
python mechanism.py fat4.[12]
```

Each batch warms both programs, then alternates order. Set the number of pairs and project names as in results.csv for the other runs. Exclude builds, setup and concurrent work. An initial timer attempt overlapped an untimed audit and was aborted. Both scored batches restarted on the quiet runner. Host contention can still vary. For LTO off export CARGO_PROFILE_RELEASE_LTO=off before building both programs and repeat the same comparisons. The independent 640-pair runs used 1–4 and the full default mask respectively. Use compiler for local binary hashes. The regression test is the only addition to the measured code. Rebuilding with it gave a byte-identical LTO-off binary. See testLog and devLog for results on the pinned and target revisions.

## Audit

Replay all 53 projects with `python replay.py` instead of just FastAPI. Run `bash stockAudit` for complete native streams and a separate debug run to collect file paths. See default.csv for coverage, exit statuses and single-run stock peak RSS deltas, validation.csv for hashes and rssMine.csv for LTO-off data. Untimed audits could overlap other checks or builds. The LTO-off eight-project timing subset uses median peak RSS over both largest batches. Other audit rows are single runs.

For Django, run `python queryOrder.py` for SQL tuple types. For related lookups copy the pinned LTO-off baseline to /tmp/base and run `python orderbug.py`. Full Django output hashes varied on repetitions of unmodified main. The logs and diffs show the exact matches. The two-path single-thread reproducer reverses only query.py and where.py. The nine-line example reverses the order of a subclass's narrowing assignment and the use of its inferred attribute.

In a disposable copy of the patched checkout, run `python /tmp/makeProbe.py`, build with LTO off and copy to /tmp/probe. From /tmp run probeStudy.py, probeMore.py, probeLast.py and probeBig.py for the four groups. After the check, the probe visits expressions and displays optional inferred types in source order. It compares path, range, type and full diagnostics on all 24 projects with predicted order changes. Only Django differed. The first 24 repeats with the original scheduler missed the full candidate hash. See dct for the subsequent complete match of all 310,392 records and diagnostics. Run matchProbe.py and probeCompare.py with argument django to repeat. This probe contributes no timings.

Extract Debian valgrind_3.24.0-3_amd64.deb into /tmp/v. Run `python fins.py fasync 4 fastapi` for default release and `python ins.py async 4 fastapi` with LTO-off executables /tmp/base and /tmp/async. The scripts first verify Cachegrind on two ELF executables containing exactly 103 and 203 instructions. They measure full-process Ir over all workers in AB and BA order. No counts enter the wall score. See fc, fgc and ca.

For the alternative build apply only g.diff against pinned main, compile as above and copy the executable to /tmp/fg. Run `bash gtrials`. Run `python compare.py` to predict the individual and combined FastAPI schedules. review.py and review.log cover 786,749 ordering cases. The independent mask_report.txt summarizes changing spaces after await to tabs on the three FastAPI modules. Modified inputs and synthetic cases are excluded from the score.
Mask bits 1, 2 and 4 retain literal matches in dependencies/utils.py, telemetry/_asgi.py and telemetry/_runtime.py respectively. Mask 7 is unmodified.
