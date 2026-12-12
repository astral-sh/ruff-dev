# Do FastAPI memory differences survive copying both executables?

**Yes for [#106](https://github.com/astral-sh/ruff-dev/pull/106).** At four threads the median native peak rose about 1.1 MiB in each batch. In a separate experiment, almost all the extra resident memory after checking was anonymous. [#107](https://github.com/astral-sh/ruff-dev/pull/107) showed no clear increase. Neither repeated a 5% wall-time reduction here. Both regressed on Uvicorn. No memory exception is warranted by this replay.

## Native results

The signed wall score is the smaller of two median paired percentage reductions. Positive means faster. RSS deltas are differences between median native process peaks. Positive means more memory. MAD is the median absolute deviation of paired time ratios in percentage points. One worker bypasses both scheduling changes.

| Project | PR | Threads | Reduction A / B (%) | Score (%) | MAD (pp) | Peak RSS Δ (KiB) | Peak RSS Δ (%) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| fastapi | #106 | 1 | 1.47 / 3.81 | 1.47 | 8.30 / 9.91 | 394 / 102 | 0.41 / 0.11 |
| fastapi | #106 | 4 | 3.82 / 2.40 | 2.40 | 3.83 / 5.46 | 1108 / 1164 | 1.06 / 1.11 |
| uvicorn | #106 | 1 | -0.27 / -0.72 | -0.72 | 10.77 / 1.87 | 48 / 244 | 0.07 / 0.37 |
| uvicorn | #106 | 4 | -3.53 / -1.76 | -3.53 | 3.78 / 2.91 | 54 / -50 | 0.08 / -0.07 |
| fastapi | #107 | 1 | -0.76 / -5.32 | -5.32 | 7.48 / 7.08 | -282 / -106 | -0.29 / -0.11 |
| fastapi | #107 | 4 | 2.15 / 2.87 | 2.15 | 3.99 / 3.46 | -186 / -140 | -0.18 / -0.13 |
| uvicorn | #107 | 1 | 2.60 / -1.22 | -1.22 | 4.58 / 5.94 | -30 / -12 | -0.05 / -0.02 |
| uvicorn | #107 | 4 | -1.37 / -1.52 | -1.52 | 2.63 / 3.79 | -152 / -176 | -0.21 / -0.25 |

The scope is two of 53 ty-ci-v1 projects from [the manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). Use FastAPI db70c3c1 and Uvicorn f2f6590 with CPython 3.12.14, running `ty check --python .venv fastapi` and `ty check --python .venv uvicorn` in the respective checkouts. Both `TY_MAX_PARALLELISM` and `RAYON_NUM_THREADS` use the reported thread count. Compiler rustc 1.98.0, release with LTO off, Xeon Platinum 8573C. No suite claim.

<details>
<summary>51 workloads outside this replay</summary>

ComfyUI, aiohttp, airflow, ansible, black, boto3, botocore, celery, core, cryptography, dask, django, flask, gradio, httpcore, httpx, jinja, langchain, langflow, luigi, manim, markitdown, matplotlib, networkx, numpy, open-webui, openai-python, pandas, prefect, pydantic, pytest, ray, requests, rich, salt, scikit-learn, scipy, scrapy, sentry-python, setuptools, sqlalchemy, starlette, streamlit, sympy, tensorflow, transformers, trio, typer, urllib3, wheel, yt-dlp.

</details>

 The original PRs include broader evidence. All 54 FastAPI and 45 Uvicorn file paths matched with multiplicity. All native runs matched in status and SHA-256 of each complete output stream. Both patches passed the 91 ty_project library tests. They permute the queue of the initial multi-worker check, with no allocator or solver changes. In #106 the selected indices are visited in ascending order, so earlier rotations leave later selected indices valid. In #107 a stable sort of a bounded slice preserves all jobs. These checks cannot rule out latent order sensitivity on other inputs.

Fresh processes ran after warmup, alternating AB/BA for 12 pairs at one thread and 40 at four. No concurrent builds or counters. Pinned CPU 0 or CPUs 0–3. Both binaries were copied before each batch and hard-linked under a common execution pathname. The two inodes exchanged roles between batches and the PR order reversed. See layout. An earlier runner disconnected before its native replay logs could be archived. No measurements from that runner enter these results.

## Separate memory experiment on FastAPI

After the full check, the first diagnostics filled a 4 KiB output pipe. Each process was observed in anon_pipe_write. Read /proc/PID/smaps and drain the pipe. All hashes matched native output. Blocking makes it possible to compare the same point near the end of each run. **This measures endpoint RSS. Only the uninstrumented runs above provide the peak measurements.**

At each thread count, randomize the order of four executables within 24 blocks after warmup. Compare the older copy of main, a fresh byte-identical copy, and fresh copies of the two patches. Subtract anonymous pages from the executable mapping so the categories do not overlap. Report mean paired differences in KiB with 95% intervals resampling whole blocks. These intervals describe repeated runs on this machine and these executables.

| FastAPI, four threads | All resident pages | Anonymous | File-backed executable |
| --- | --- | --- | --- |
| Fresh main minus older main | 2230 [1796, 2641] | 49 [−368, 458] | 2181 [2106, 2259] |
| #106 minus fresh main | 1092 [768, 1426] | 1010 [693, 1295] | 82 [−59, 224] |
| #107 minus fresh main | −153 [−481, 172] | −127 [−407, 154] | −26 [−146, 106] |

At one thread the mean anonymous changes for #106 and #107 were −5 and −11 KiB. Executable mappings can explain part of the spread between runs using copies of different ages. This experiment does not isolate age from page-cache state or identify what allocated the anonymous pages. The matched-copy observations support a real memory tradeoff for #106 at four threads.

## Reproduction

Extract raw.tgz under /workspace/expo. The actual file pins project SHAs, Python, dependency freezes and exact check arguments. Create /workspace/proj/fastapi and /workspace/proj/uvicorn and populate their .venv environments accordingly. The platform file records the compiler and CPU. Build from /workspace/work at astral-sh/ruff aa767877ceec82cce3b8359929443b0496303934. The patches are the diffs of #106 ed96079c and #107 5e222cf9. The hashes file identifies the artifacts. For instruction counts, install Valgrind 3.24.0 under /tmp/vg. Run on Linux with four CPUs available. Allow the original main copy to remain cached before starting. Its age and mapping behavior will vary.

```sh
cd /workspace/work
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.98.0 fetch --locked
cargo +1.98.0 build --offline --locked --release -p ty
cp target/release/ty /tmp/base
cd /workspace/expo
bash build.sh 106
bash build.sh 107
bash study
bash counts
python report.py 106 107
python memory.py
```

The .1 and .2 JSONL files list native pairs in baseline, candidate order. Fields are elapsed ms, wait4 peak KiB, status, stdout and stderr SHA-256, CPU ms, voluntary and involuntary switches. The plain file summarizes timings and intervals from 2,000 resamples of adjacent AB/BA blocks. The memory file lists means for old main, fresh main, #106 and #107, then differences with intervals for fresh minus old, #106 minus fresh, #107 minus fresh and #107 minus #106. The smaps file contains every snapshot summary. Wall and RSS results from the native runs exclude these snapshots.

## Instruction fallback

Separate four-thread whole-process Cachegrind runs (AB then BA, all workers serialized by Valgrind) reproduced 2,000,004 instructions for the static loop in loop.s. The Valgrind log total and profile summary agreed, and both output streams and exit codes matched the native checks. Separate workloads ran concurrently during counting. Signed percentage reductions in instructions were −0.037 / −0.028 on FastAPI and +0.443 / +0.200 on Uvicorn for #106. For #107 they were −0.090 / +0.535 on FastAPI and −0.251 / +0.244 on Uvicorn. None qualify. The .count files record instruction totals in place of elapsed time and omit memory. These observations are excluded from wall scores.
