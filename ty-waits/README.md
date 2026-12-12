# FastAPI independent sham-controlled replay of astral-sh/ruff-dev #106 ed96079
Baseline astral-sh/ruff aa767877ceec82cce3b8359929443b0496303934.

Use the lock and checkout commands from PR #106 (ty-await/README.md).
My screen checks 1/53 projects. aw.missing lists the other 52. freeze
contains exact selected paths, Python and packages from this runner.
The original 53-project audit has no omissions. The diagnostic exception
for Django is described and reproduced in the PR. There are no exceptions
in this FastAPI replay. The bytes of 106.patch and earlier aw.patch differed
only in the index line.

Build at baseline and after git apply 106.patch. Extract study.tgz to inspect the scripts, patches, pairs and checks.
This study reused the
previous benchmarker's base and aw executables with hashes verified.
CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 build --locked --offline --release -p ty
Save as base and aw respectively. ln base sham. Same original checkout
and compiler for both builds. Unchanged allocator settings. Project tests
repeat on the patched checkout with
`CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 test --offline --locked --release --config 'profile.release.package.ty_python_semantic.opt-level=0' -p ty_project --lib` (91 passed). The opt-level override is
only for tests. No build overlaps the actual measurements. The interrupted
pilot had a runner collision and is excluded entirely.

Use projects/fastapi/ and projects/fastapi/.venv for checkout and environment.
Start in a clean directory. The Python scripts expect Linux and Python 3.11+.

```
python measure.py aw files 1 1 fastapi >files
python replay.py
python summary.py aw >aw.csv
python summary.py sham >sham.csv
python bootstrap.py
```

Sham uses the same inode as base. Both candidate and sham comparisons
hardlink the process to the same executable pathname each time. All
pairs run as fresh CLI processes. Two warmup pairs per arm/thread/batch,
alternate AB and BA, randomly interleave two-pair blocks using seed 31,
reverse order and thread groups in the second batch. No trimming.
The full stdout/stderr digests and status are checked across all timed
arms. Files are validated with independent -vv runs. Time excludes moving
links and hashing diagnostics. RSS comes from wait4 ru_maxrss in KiB.
Reported median of paired speed ratios and smaller reduction for score.
Bootstrap 95% percentile interval of 5000 resampled non-overlapping
8-pair blocks at four threads, 2 pairs at one. The steal fraction is
aggregate /proc/stat hypervisor steal over wall durations with five
vCPUs and 100 ticks/second. The worker pool can use all CPUs.

Instruction counts are Cachegrind full-process Ir, including threads,
individually verified against the logfile and profile row sum.
Calibration executable built with gcc -nostdlib -static -o cal cal.s.
This gave 2,000,004 instructions as expected with Valgrind 3.24.0
(`valgrind --tool=cachegrind --cache-sim=no --branch-sim=no ./cal`).
For a system installation, link `vg` to `/` in the study directory
and use `python measure.py aw ir 1 1 fastapi > ir`.
Never include the counter or probe in wall-time scores or memory data.

Mechanism experiment. Apply probe.patch to pinned main, build separately
with the same settings and save as probe. python probe.py then python
reduce.py. SPREAD toggles the PR in one binary. File intervals frame
check_program_file. Gap begins at Salsa WillBlockOn and ends at the next
Salsa event on that worker. Gaps include logging, rescheduling and any
work until that event. They approximate wait duration. Summed gaps
double-count concurrent workers. any_wait_ms takes the union instead.
File names label the active outermost file jobs on the physical workers.
Nested scope jobs can steal work. File labels do not establish causation
or identify the source location of the blocked query. Instrumentation
changes timing and thus the event sequence. Ignore probes for grading.
The probe measurements are in profile.csv. To review time trends and RSS tails on public measurements, copy 95cf5f3/ty-await as public/ and run python tails.py and python stability.py.
