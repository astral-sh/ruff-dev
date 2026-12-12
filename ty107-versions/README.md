# Conservative promotion of delayed importers and FastAPI release sensitivity

This subset study tests the exact code change of [ruff-dev #107](https://github.com/astral-sh/ruff-dev/pull/107) at 5e222cf9986591e0960f99d95ebcf075ea219dcb (P) and a variant (O) on aa767877ceec82cce3b8359929443b0496303934 (A). The published policy sorts by number of imported bundled modules. O promotes only importers outside the initial group with a strictly higher count than all files ranked 2 through W by size. Stable sorting on the excess above this threshold preserves every other file's position relative to the others. It keeps the largest file first, inherits the existing bounded scan and pays for scanning the W−1 initial files twice. No inputs, inference rules, dependency lookup behavior or allocators change. Header scanning is approximate. Unusual formatting, comments, multiline strings and shadowed bundled names can give misleading hints.

Earlier FastAPI tags are sensitivity checks on the same environment. Only the checkout changes. The editable package metadata and dependency pins remain those of the frozen revision. These observations do not qualify separately. The 11 extra workloads test O only. Missing projects for P are named in missing.txt. The extra cases subtract secondary/list from this list. The measured subset excludes large projects where the scheduling hint is disabled. Full corpus for P is in the existing PR.

## Reproduce

Use the extracted directory at /workspace/study, CPython 3.12.14 and Rust 1.98.0 on Linux. Clone Ruff into /workspace/ruff and check out aa767877. The file /workspace/ty-env.sh should set Rust tool paths or be empty if these tools are already on PATH. Identical locked release builds disable LTO. No native timing overlapped compilation or counting. All times are lengths of fresh processes. The launcher uses identical executable paths, rotates physical files across arms, verifies their hashes and warms each time they move, alternates order each pair and reverses the starting order between batches. System and compiler details are in system and compiler. Detailed counters in raw records include elapsed ns, CPU seconds, faults, switches and peak RSS in KiB from wait4. Every process must match the baseline status and byte hashes of both diagnostic streams. Debug logs independently verify the checked file set. Audits record those sets and hashes. The comparison does not directly inspect unreported inferred types.

The harness and calibration loop derive from the [independent #107 replay](https://github.com/astral-sh/ruff-dev/blob/4b54f4f2387fb18142c876f3da2201741141d84c/ty-wheel-replay/README.md). Python environment setup and pins derive from [the author's study](https://github.com/astral-sh/ruff-dev/blob/cfaa4ca4315b390ff514ef1c3aca1a8a3a283023/ty-import/README.md) and [the full corpus audit](https://github.com/astral-sh/ruff-dev/blob/af63d17d445425e9f932edfe885fd9d0b0e8090e/ty-bundled-review/README.md).

Use a clean copy of the scripts, without old logs, tags, audits or raw files. Unpack Valgrind 3.24.0 into /tmp/vg or adjust paths. The calibration loop must report 200,004 instructions. Each count runs the full check with four threads using Cachegrind instruction references, serialized by Valgrind, without cache or branch simulation. Counter pairs use opposite orders, with a common reference for P and O. Native RSS and wall times exclude instrumentation.

```sh
cp manifest freeze /tmp/
python3.12 replay.py fastapi wheel
cp secondary/freeze /tmp/freeze
python3.12 replay.py $(cat secondary/list)
for t in 0.141.1 0.150.0 0.160.0; do
  git -C ../proj/fastapi fetch --depth=1 https://github.com/fastapi/fastapi refs/tags/$t:refs/tags/$t
done
bash build.sh
gcc -nostdlib -static verify.S -o /tmp/cal
VALGRIND_LIB=/tmp/vg/usr/libexec/valgrind /tmp/vg/usr/bin/valgrind --tool=cachegrind /tmp/cal
python3 counts.py >counts
bash run.sh
python3 summary.py >summary
(cd secondary && python3 ../summary.py >summary)
python3 report.py
python3 priority.py >priority
(cd secondary && python3 ../priority.py >priority)
```

results.csv reports each batch. Positive wall reductions indicate faster checks. Positive memory changes indicate more memory. RSS uses the median of native per-process peaks. Paired ratio deviations are measured from the batch median in percentage points. The score uses the smaller reduction. If either batch records 10% or more stolen CPU ticks, withhold wall qualification. Guest steal excludes some shared host effects.

Run `python3 contrast.py > contrasts.csv` for a sensitivity check. O/P compares the two candidates from the same round directly. A/A uses the two identical baseline runs in that round. These contrasts use randomized order and are separate from the ty-ci-v1 scores. A 95% percentile bootstrap resamples two-round AB/BA blocks within a batch 5,000 times. It cannot account for slower trends, variation across machines, or other systematic effects.

## Results

On the frozen four-thread FastAPI check both policies saved about 3–4%. The selective policy avoided the Wheel slowdown, but it did not achieve a qualifying reduction on any of its 13 tested projects. The largest repeated four-thread regression for selective promotion was HTTPX (1.22%, 0.87% slower). Black and uvicorn were also slower in both batches despite unchanged scheduling. Variation is substantial, especially in the one-thread negative controls. The maximum observed increase in batch median RSS was 898 KiB (0.88%). The largest named importer was already among the first Wheel files. The selective policy left the entire original Wheel queue unchanged. Direct same-round O/P on Wheel gave 4.71% and 3.30% reductions with 95% block intervals [2.05, 5.83]% and [0.67, 6.46]%.

P passed 91 tests and O passed 92. All 483 files matched for O at one and four threads. All 69 files in the two current projects matched for P. The three extra versions of FastAPI also matched all diagnostic streams, file sets and statuses. No exceptions. See missing-own.txt for O and missing.txt for P. Full results for both thread counts including every tested project and per-batch RSS are in results.csv.

Four-thread results on the focal projects follow. Only the rows labeled current are the frozen revisions. All reductions are wall-time percentages.

|Project|Tag|Arm|Pairs per batch|Reductions (%)|Smaller (%)|MAD (pp)|Peak change (KiB)|Peak change (%)|
|---|---|---|---:|---|---:|---|---|---|
|fastapi|0.141.1|O|24|1.3456 / 2.6671|1.3456|3.0269 / 3.4873|-628 / -1048|-0.6536 / -1.0887|
|fastapi|0.141.1|P|24|0.5436 / 0.7677|0.5436|1.9727 / 4.8346|-1164 / -1414|-1.2085 / -1.4694|
|fastapi|0.150.0|O|24|1.4203 / 1.1338|1.1338|3.9644 / 6.0975|-968 / -436|-0.9674 / -0.436|
|fastapi|0.150.0|P|24|1.831 / 2.3069|1.831|5.2564 / 3.5911|-1332 / -66|-1.3267 / -0.0664|
|fastapi|0.160.0|O|24|1.4198 / -0.1785|-0.1785|3.6823 / 4.4987|100 / 246|0.0992 / 0.2444|
|fastapi|0.160.0|P|24|-2.8591 / -1.0888|-2.8591|4.1037 / 4.4997|38 / -192|0.0379 / -0.1914|
|fastapi|current|O|48|3.5409 / 3.7619|3.5409|3.9109 / 3.5121|424 / 898|0.4131 / 0.8773|
|fastapi|current|P|48|3.1571 / 3.8308|3.1571|3.7097 / 4.3201|44 / 20|0.0429 / 0.0195|
|wheel|current|O|48|0.7618 / 0.4997|0.4997|2.2476 / 3.5109|82 / 44|0.142 / 0.0761|
|wheel|current|P|48|-2.2796 / -3.0664|-3.0664|5.4894 / 4.4978|68 / 130|0.1176 / 0.2249|

Instruction counts were an independent fallback for the frozen focal workloads. Neither qualified. See counts, cal.log and the ir percentages in simple. On FastAPI P saved 0.32% in one pair and added 0.14% in the other. O saved 0.37% and 0.66%. Both added less than 0.14% on Wheel. Scheduling principally alters which queries can overlap. A low instruction gain alone does not disprove a native wall-time gain.

See ablation/README.md for a follow-up. The four-thread check improves by 1.39–2.52% in all four batches when only the count assigned to telemetry/_api.py increases from 6 to 7. This moves that file from fifth to third and postpones _compat/v2.py to fifth. The control uses an experimental binary for both arms, leaving the Python sources untouched. It is separate from wall-time scores against main.
