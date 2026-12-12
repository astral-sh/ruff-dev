## Independent paired comparison with randomized CPU affinity

FastAPI four-thread ty-ci-v1 reduction 2.09% (3.53%, 2.09%). This run missed the 5% threshold.
One-thread score −3.67% (−0.13%, −3.67%). Both serial intervals include zero.
At four threads, process CPU divided by wall time rose 3.29 → 3.45 and 3.29 → 3.44.
Mean process CPU time increased by 13.4 and 15.7 ms. Median peak memory rose by
1,226 KiB (1.20%) and 1,314 KiB (1.28%). Peak maxima rose 568 KiB (0.54%) and
524 KiB (0.50%). Neither Cachegrind pair met the instruction threshold.
See report.csv, counts and tests. Instruction runs overlapped tests and validity checks.
No build, test, trace or instruction count ran alongside timed native checks.

## Replay Django deterministically

Run bash setup-django.sh then python matrix.py. It needs only unmodified main,
checks all 909 files, verifies the sorted check list, and runs all four input orders
both with and without logging. See matrix.log. The two swaps independently
switch the previously reported diagnostics involving query.select and lookup.rhs.
No files or environments change. IDs 0–3 in matrix.log match the complete
parallel baseline, LTO-off candidate, default candidate and serial baseline streams
in the original study. The logged check sequence changes in just two positions
for each swap. Separately, after 24 four-thread tries missed the rare variant,
cycling through 4, 3 and 2 threads reproduced it on the 64th try (4 threads).

## Setup

Copy the contents of this directory to /workspace, with a sibling copy of
the original ty-await evidence directory under /workspace/ty-await.
Use a fresh checkout and a stock Rust 1.98.0 installation.
In a standard installation use an empty /workspace/ty-env.sh.

Independent reproduction of astral-sh/ruff-dev #106 ed96079c899bec438257b9110a956969b743de5e.
FastAPI only. Baseline astral-sh/ruff aa767877ceec82cce3b8359929443b0496303934 in /workspace/ruff.
106.diff is git diff HEAD^ HEAD of the PR head including test. Relative paths refer to /workspace.
No changes to allocator or solver. Run bash build.sh with Rust 1.98.0/Cargo available
(ty-env.sh sets up the runner paths). The release profile overrides are LTO=off and 16 codegen units.
Use ty-await/fastapi.json from public evidence revision 95cf5f3fff174d4ea7e8c3a0667564026f0959d3.
Check out the recorded FastAPI SHA in /workspace/proj/fastapi. From there run
  uv venv -p python3.12 .venv
  uv pip install --python .venv -r ../../freeze
  uv pip freeze --python .venv | diff - ../../freeze
Then from /workspace run
  bash run.sh > stats
  bash tests.sh > testlog 2>&1
  python analyse.py b1 b2 > report.csv
  python mask.py > effects.txt
Both analysis scripts use NumPy. b1 and b2 contain validation hashes and comparative rows.
Field order in raw arrays is elapsed ms, Linux wait4 peak RSS KiB, process CPU ms, voluntary switches, involuntary switches.
Execution order is the order of keys in each row. Warmup (block -1) is excluded. No timing filters.
t=4 omits vCPU k, t=1 uses vCPU k. In each ten-pair block we randomize the order of masks;
each mask sees a pair in both orders. Batches use separate invocations, reverse order and independent seeds.
First verify exact sorted file lists via debug logs. Timed commands inherit affinity, use no instrumentation
and verify exit and both complete byte stream hashes after timing. Reporter mask -1 pools all masks.
Variability uses median absolute deviation of individual relative reductions and percentile CIs resampling
10-pair blocks within a batch. Serial case has only six blocks. The permutation analysis is exploratory.
It tests a sharp null of no affinity effect and assumes no carry-over dependence on the previous mask.
Available capacity is t times elapsed. Unused capacity includes waiting, serial work, process launch,
VM scheduling and any measurement overhead. It cannot attribute reductions to any particular cause.
Run bash setup-django.sh then python mini.py and python django-order.py to reproduce
the public exception on unmodified baseline only. These are derivatives of
orderbug.py and queryOrder.py from the PR study. Run python audit.py against the public
ty-await evidence directory and manifest to verify its coverage and peak memory table.
For instruction cross-check, download Debian trixie valgrind_3.24.0-3_amd64.deb to /tmp/vg.deb
and run bash count.sh. Full-process Cachegrind Ir (serialized, all threads), alternating ABBA.
Static probe executes exactly 2,000,004 instructions. Native peak RSS only.
python tails.py compares nearest-rank quantiles of distributions of process peak RSS (KiB).
All-state PR search included the three named repositories. The nearby actual changes
address size ordering (ruff 30941, 30985, 31114), recorded sizes (31304), incoming
imports (31109), stub tasks (astral-sh/ruff-dev 96), outgoing import overlap (99),
top-level bindings (104), and tree retention (charliermarsh/ruff-dev 10, 13, 14, 19).
The PR under review (106) uses literal await counts in a bounded prefix. Sorted winner
indices guarantee next+1 <= i. Each rotation touches only positions <= i. Later
indices therefore stay valid. A missing or duplicate file would change the
observed file list. It cannot change solver or allocator logic, but order can affect
query cycles. No duplicate PR is proposed here.
Run python grade.py to reproduce scores. The audit lists workloads omitted from local timing.
