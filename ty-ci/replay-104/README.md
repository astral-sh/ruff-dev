# Black and aiohttp on a four-CPU Linux runner

This independent ty-ci-v1 replay of [#104](https://github.com/astral-sh/ruff-dev/pull/104) found **no repeatable 5% wall-time reduction** on either project. Four-thread results were close to zero in both batches. Voluntary context switches fell, but CPU time rose. The other measurements on the PR illustrate how much the result can vary between runners.

The full CLI checks compare `aa767877ceec82cce3b8359929443b0496303934` against that revision plus the exact diff at `a6ea6dbab15c9faa6b264c92570307c96b92d0ac`. Locked release, LTO off for both, Rust 1.98.0, CPython 3.12.14. All 94 `ty_project` library tests passed. Debug logs confirmed identical lists of 43 Black and 52 aiohttp files. Every process, including the instruction runs, had the same exit status and byte-identical stdout and stderr as its unmodified counterpart. Timing covers 2/53 projects. `confirm.missing` names all 51 omissions.

## Wall time and memory

Positive wall reductions mean faster checks. Each score is the smaller reduction in the median paired candidate/baseline ratio across the two batches. Peak RSS is the median of uninstrumented per-process maxima measured with `wait4`. Changes show candidate minus main.

| Project | Threads | Pairs per batch | Batch A | Batch B | Score | Peak RSS change A / B |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Black | 4 | 96 | −0.59% | +0.05% | **−0.59%** | +384 / +370 KiB (+0.36 / +0.35%) |
| aiohttp | 4 | 96 | −0.60% | +0.08% | **−0.60%** | −284 / −370 KiB (−0.26 / −0.33%) |
| Black | 1 | 12 | −13.09% | −6.55% | −13.09% | −132 / −120 KiB (−0.13 / −0.12%) |
| aiohttp | 1 | 12 | −5.70% | +3.05% | −5.70% | −242 / −132 KiB (−0.23 / −0.13%) |

The scheduling change is inactive at one thread. Treat the short serial batches as noise controls. Four-thread ratio MAD was 9.34 / 11.60 percentage points for Black and 8.13 / 8.67 for aiohttp. The upper endpoints of all four nominal 95% bootstrap intervals were below 2.70% improvement. This uses 2,000 resamples of adjacent AB/BA pairs and may underestimate slow changes in host load.

Median voluntary switches dropped from 138 to 114.5 and 139.5 to 120 on Black, and 151 to 128 and 153 to 130 on aiohttp. The paired median CPU time increase was 1.66 / 2.83% on Black and 3.17 / 2.26% on aiohttp. Average active cores, measured as CPU time divided by wall time, increased 0.68 / 2.41% and 2.15 / 2.50%, respectively.

The runner reported five Xeon Platinum 8573C vCPUs, a quota of four, and 3.40–4.70% host steal during the four-thread batches. No build, installation or instruction counting overlapped timing. All native launches used CPUs 1–4, a single executable pathname and separate temporary stdout and stderr files. Hard-link replacement and hashing were outside the timer. The second batch reversed project order and started with BA.

## Instruction counts

Whole-process Cachegrind 3.24 Ir across all four threads, AB then BA. A statically linked countdown loop verified the expected 20,004 instructions. These results are separate from the wall-time scores.

| Project | Batch | Main Ir | Candidate Ir | Reduction |
| --- | --- | ---: | ---: | ---: |
| Black | A | 2,866,323,999 | 2,876,956,341 | -0.371% |
| Black | B | 2,862,596,078 | 2,870,258,689 | -0.268% |
| aiohttp | A | 3,611,131,626 | 3,622,201,137 | -0.306% |
| aiohttp | B | 3,612,100,117 | 3,613,906,632 | -0.050% |

## Review of the scheduling hints

The file rotations preserve membership. Choosing the earliest maximum gives larger files precedence on ties. The score is a cheap text heuristic. It can count an `else:` or an example inside a docstring as a binding.

I simulated the four-thread selections using the exact 53-project file sets from [the frozen corpus](https://github.com/astral-sh/ruff-dev/tree/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci). I matched the hashes of the sorted paths, checked all 847 scores against the Rust helper, and removed hits on lines that did not start a module-level class, type alias, assignment or annotated assignment in Python's AST. This models the initial schedule only.

Black and aiohttp still select the same files in the same order. All 56 selected Black hits and 104 of 105 aiohttp hits matched. Pydantic had only 76 real hits out of 122. Filtering changes the initial membership in Ansible, NumPy, Pydantic, Salt, Sentry, Starlette, SymPy and Transformers, and swaps two slots in Requests. An analogous filter changed no decisions for the import or await heuristics in #99 and #106. This review does not assess a combined patch.

## Reproduce

Download [data.tar.gz](data.tar.gz) and extract the files to `/workspace/work`. `freeze` records all SHAs, paths, Python builds and dependency versions. It matched the published freeze byte for byte. `host` and `sha` record the compiler, machine and binary fingerprints. Start with the pinned checkout in `/workspace/ruff`, Rust 1.98.0, CPython 3.12.14, uv 0.12.19 and a writable `/workspace/proj`.

```bash
cd /workspace/work
cp manifest freeze /tmp
python replay.py black aiohttp
bash build base bind
taskset -c 1-4 python run.py new1 12 1 bind black aiohttp
taskset -c 1-4 python run.py new4 96 4 bind black aiohttp
python summary.py new4 new1
```

The archive includes the original `replay` and `confirm` JSONL files and CSV summaries. Each raw pair lists main first, then candidate. Each native datum is elapsed ns, peak KiB, CPU seconds, voluntary switches, involuntary switches. `sig` lists exit status and separate stdout/stderr SHA-256 hashes. Recalculate with `python summary.py confirm replay ir2 ir4`.

For the instruction runs extract Debian's Valgrind 3.24.0-3 amd64 package to `/workspace/vg`. Run each command outside timing.

```bash
gcc -nostdlib -static irasm.s -o /tmp/control
export VALGRIND_LIB=/workspace/vg/usr/libexec/valgrind
../vg/usr/bin/valgrind.bin --tool=cachegrind /tmp/control
python run2.py newir 0 4 bind aiohttp black
python summary.py newir
```

To reproduce the scheduling review, install the remaining projects with `replay.py` and the project names as arguments. Then run the following commands.

```bash
python match.py
python extra.py
python order53.py >order53.jsonl
python verify_hint.py order53.jsonl
python syntax.py >syntax.jsonl
python syntax_summary.py
```
