# Independent Rust 1.100.1 replay on FastAPI and Black

**FastAPI db70c3c scored 3.91% and Black 6afc958 scored 2.07% at four threads.** Neither reached 5% in both batches here. 91 project tests passed. Both builds checked the same files, returned status 1 and printed identical diagnostics in each configuration. This is a 2/53 replay. See [draft #107](https://github.com/astral-sh/ruff-dev/pull/107) for the separate full-corpus audit and qualifying studies. [Download scripts, locks and raw results](evidence.tgz). The summary also reports absolute peaks, maximums, process order, confidence intervals, CPU utilization and context switches.

FastAPI's benchmark installation emits 15 diagnostics. Installing FastAPI's optional OpenTelemetry SDK and HTTP exporter removes nine missing imports from telemetry/_runtime.py. That environment also improves at four threads, by 6.68 / 6.12%. This supplemental result is excluded from the score. The difference between environments in mean log time reduction is uncertain. The matched-block bootstrap 95% intervals in percentage points are [−1.72, 5.67] and [0.20, 7.68]. Mean log contrasts are separate from paired median scores.

Under both environments, the patch raises median CPU time divided by elapsed time from about 3.25 to 3.42. Median voluntary context switches fall by 21–26. This is consistent with improved parallel utilization. The time results are noisy, particularly with one thread where the scheduler is unchanged.

The same-binary FastAPI experiment repeats the pattern observed in the release builds. Reordering the entire window improves by 5.63 / 3.87%, starting only the top four by 3.52 / 2.16%, and reordering only later files by 1.02 / 1.26%. Promoting telemetry/_api.py alone improves by 1.94 / 3.37%. The bootstrapped full-vs-tail contrast in log time improvement excludes zero in both batches. The full-vs-head contrast excludes zero only in the second. The first four files matter. Evidence for an additional gain from later files is weaker. Median peak RSS relative to each arm's control rose 1,212 / 1,118 KiB for head alone, versus 84 / 88 KiB for full.

## Paired results

Each cell shows batches 1 and 2. Native memory uses the median across process peaks. Positive time or instruction reductions mean faster or less work. The Black and FastAPI .venv comparisons against main are the two graded workloads. The base arm labels identical controls.

| Workload | Threads | Comparison | Pairs per batch | Time reduction (%) | MAD (pp) | Median peak RSS Δ (KiB) | RSS Δ (%) |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| black.venv | 1 | bundled | 32 | -1.08 / 1.52 | 10.30 / 10.27 | 126 / 210 | 0.13 / 0.21 |
| black.venv | 4 | base | 40 | 0.12 / -0.76 | 7.28 / 11.39 | -112 / -108 | -0.11 / -0.10 |
| black.venv | 4 | bundled | 160 | 2.07 / 2.28 | 6.56 / 8.27 | -98 / -28 | -0.09 / -0.03 |
| fastapi.extras | 1 | bundled | 32 | 4.48 / -0.77 | 8.85 / 14.11 | 254 / 230 | 0.25 / 0.23 |
| fastapi.extras | 4 | base | 40 | -0.59 / -0.47 | 4.92 / 10.53 | 104 / -374 | 0.10 / -0.35 |
| fastapi.extras | 4 | bundled | 160 | 6.68 / 6.12 | 5.94 / 6.94 | 408 / 388 | 0.38 / 0.36 |
| fastapi.venv | 1 | bundled | 32 | -12.47 / 8.98 | 11.69 / 8.83 | 154 / 220 | 0.16 / 0.23 |
| fastapi.venv | 4 | base | 40 | 1.00 / -0.05 | 6.41 / 6.73 | 8 / 158 | 0.01 / 0.15 |
| fastapi.venv | 4 | bundled | 160 | 5.07 / 3.91 | 5.97 / 9.76 | 174 / 194 | 0.17 / 0.19 |
| fastapi.venv | 4 | probe api | 64 | 1.94 / 3.37 | 5.71 / 6.27 | -578 / -156 | -0.56 / -0.15 |
| fastapi.venv | 4 | probe base | 16 | 0.33 / 0.63 | 7.57 / 5.03 | -828 / -202 | -0.80 / -0.20 |
| fastapi.venv | 4 | probe enc | 64 | 0.69 / 0.66 | 5.74 / 4.52 | -8 / 214 | -0.01 / 0.21 |
| fastapi.venv | 4 | probe full | 64 | 5.63 / 3.87 | 3.67 / 3.74 | 84 / 88 | 0.08 / 0.09 |
| fastapi.venv | 4 | probe head | 64 | 3.52 / 2.16 | 4.71 / 3.33 | 1212 / 1118 | 1.18 / 1.09 |
| fastapi.venv | 4 | probe tail | 64 | 1.02 / 1.26 | 3.44 / 6.98 | -144 / -550 | -0.14 / -0.53 |
| fastapi.venv | 4 | probe utils | 64 | 1.49 / 0.07 | 5.29 / 4.79 | -72 / -16 | -0.07 / -0.02 |

### Cachegrind instruction reduction

- black.venv 1 thread(s) -0.001 / 0.004 %
- black.venv 4 thread(s) 0.289 / -0.191 %
- fastapi.venv 1 thread(s) -0.006 / -0.004 %
- fastapi.venv 4 thread(s) 0.481 / 0.605 %
## Reproduction

The exact candidate is bundled.diff from astral-sh/ruff-dev #107. It is the only graded implementation here. Neither the one-binary scheduling ablations nor FastAPI with additional dependencies are grader comparisons.

Use the freeze and manifest from public astral-sh/ruff-dev 95cf5f3fff174d4ea7e8c3a0667564026f0959d3, ty-await/. Run python setup.py fastapi black in /workspace/study. The script installs the exact freeze for the two selected projects into /workspace/proj/$name/.venv, and verifies paths and the installed package list. The other 51 names in the original freeze were not replayed here. For the extras sensitivity comparison run uv venv -p 3.12.14 .extras followed by uv pip install --python .extras --no-deps -r /workspace/study/extras.lock in /workspace/proj/fastapi. Nine unresolved-import diagnostics disappear compared with the manifest installation on unmodified main.

In /workspace/ruff (astral-sh/ruff aa767877ceec82cce3b8359929443b0496303934) use cargo +1.100.1 build --locked --release -p ty for both builds. Save target/release/ty as /tmp/base. Apply bundled.diff with git apply, rebuild and copy to /tmp/bundled. No feature, allocator, or profile overrides. In a second checkout at the same baseline with bundled.diff applied, run CARGO_PROFILE_DEV_DEBUG=0 cargo +1.100.1 test --locked -p ty_project. For the one-binary comparisons, run python /workspace/study/explore.py after tests there, rebuild, save as /tmp/probe. This probe is a FastAPI-only experiment. Never ship it.

From /workspace/study, with the runner otherwise idle and all builds finished, use the python commands in grade in order. Then python run.py probe explore fastapi and python summary.py *.wall *.ir *.explore > summary.csv. Debian trixie valgrind_3.24.0-3_amd64.deb unpacked via dpkg-deb -x to /tmp/vg. Cachegrind Ir from the whole process, cache and branch simulation disabled, summary checked against log. Valgrind serializes execution, so four-thread scheduling and work can differ from native runs.

Each pair uses fresh CLI processes via the same hardlink path, no debug logging for timing. Python time.perf_counter_ns around Popen and wait4. Capture full stdout and stderr to temporary files and check each exit and both byte-stream digests. Verify the sorted nonempty checked paths with untimed debug logs. Three warmups per binary per thread and batch. Alternate ABBA (batch 0) or BAAB (1). Shuffle identical-main pairs and FastAPI environment blocks with fixed seeds. No outliers discarded. Native ru_maxrss is KiB. Report per-batch medians, differences of medians and maximum peaks, voluntary context switches and CPU time/elapsed time. Positive paired improvement means faster. MAD, approximate 95% intervals (bootstrap resampling four adjacent pairs), AB-only and BA-only gains use percentage points. Controls and effect contrasts from interaction.py are exploratory and never affect the score.

On the supplementary FastAPI probe all arms scan the same headers. Base undoes the reorder. Head starts with the batched proposal's first four then uses size order. Tail starts with size order's first four then the proposal's relative order. Api, enc and utils promote a single file to second. Full reorders the entire window. No independent efficacy claim about shipping these alternatives. Same-binary contrasts remove a code-layout difference but still include some noise. They help identify which sequence changes actually matter.

Unreplayed workloads on this runner

ComfyUI, aiohttp, airflow, ansible, boto3, botocore, celery, core, cryptography, dask, django, flask, gradio, httpcore, httpx, jinja, langchain, langflow, luigi, manim, markitdown, matplotlib, networkx, numpy, open-webui, openai-python, pandas, prefect, pydantic, pytest, ray, requests, rich, salt, scikit-learn, scipy, scrapy, sentry-python, setuptools, sqlalchemy, starlette, streamlit, sympy, tensorflow, transformers, trio, typer, urllib3, uvicorn, wheel, yt-dlp

Instruction fallback uses one AB pair and a second BA pair per workload and thread count. Warmups, shuffles and longer batches apply to native tests. The exploratory probe tests six orders and control timing only. Times under Valgrind and its RSS are never sampled for grading.
