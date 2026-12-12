# Gradio and FastAPI four-thread replay of ruff-dev#106

An independent fixed-affinity runner found a smaller improvement than the 5% target. The results apply to these two projects. The full-project checks used the same release settings, with LTO disabled, and neither patch nor build changed the allocator. Positive reductions mean faster. Each score is the smaller of two median paired wall reductions.

| Workload | Threads | Pairs per batch | Batch 1 | Batch 2 | Score | Peak RSS change by batch |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Gradio | 4 | 64 | 6.26% | 4.14% | 4.14% | −284 / −322 KiB (−0.11 / −0.13%) |
| Gradio | 1 | 10 | −0.77% | −2.06% | −2.06% | +38 / +68 KiB (+0.02 / +0.03%) |
| FastAPI | 4 | 80 | 3.06% | 2.57% | 2.57% | +1,342 / +1,470 KiB (+1.30 / +1.42%) |
| FastAPI | 1 | 10 | 0.31% | −11.03% | −11.03% | +392 / +112 KiB (+0.41 / +0.12%) |
| FastAPI repeat | 1 | 60 | −1.29% | 2.94% | −1.29% | +210 / +198 KiB (+0.22 / +0.20%) |

On Gradio at four threads, ratio MAD was 5.57 / 6.92 percentage points and exploratory 95% intervals were [4.83, 7.63]% and [1.02, 8.65]%. The intervals resample adjacent blocks of four pairs with replacement 4,000 times. Both process orders favored the patch, though baseline-first medians were smaller at 3.98 / 3.10%. Median paired increases in CPU/wall were 5.38 / 5.03%. This is consistent with better parallelism. It cannot identify which individual queries blocked.

One thread bypasses the scheduling change. The large one-thread FastAPI regression did not persist with 60 pairs. Whole-process Cachegrind 3.24.0 instruction counts changed by less than 0.003% in both one-thread FastAPI pairs. Four-thread instruction reductions on Gradio were +0.06 / −0.12%, and FastAPI +0.67 / −0.11%. These counts include synchronization and Valgrind serializes thread execution. There is no instruction claim.

## Reproduction

Download and unpack data.tgz in a fresh /workspace. Run bash replay.sh with CPython 3.12.14, uv, Rust 1.98.0 and Valgrind 3.24.0. It uses a git checkout in place of the original source archive for aa767877ceec82cce3b8359929443b0496303934. The included patch is the diff of ed96079c899bec438257b9110a956969b743de5e. The resulting library blob is 4eebf4092d8fc30d39ddd02cabbc48b01dd3781d. A separate rebuild of the reference binary was byte-identical. The files actual and ctmanifest record dependency pins, checkout SHAs, Python versions, commands and the pinned benchmark manifest. The setup scripts adapt the [shared freeze](https://github.com/astral-sh/ruff-dev/tree/ba2446ce4dfd29149e4e7ec93e59d1920f212226). For a quick arithmetic replay, run python ctanalyze.py AW FC GR.

The native checks ran on an idle Xeon Platinum 8573C Linux guest with five CPUs and a four-CPU quota. Four-thread checks used CPUs 0–3 and one-thread checks used CPU 0. VM steal varied by batch. No build or profiling job ran alongside the timings. Each CLI process used the same executable path, with relinking before timing. Warmup pairs were discarded. Each batch alternates AB then BA. Other projects ran between some FastAPI batches. The replay script omits unrelated workloads and runs the counters sequentially. Static programs of 100 and 500 NOPs verified the counter with 103 and 503 references. See ctcal.

The AW, FC and GR files represent FastAPI, the longer one-thread repeat, and Gradio. Each .1 and .2 file has pairs [main, patch] recording elapsed ms, native wait4 peak KiB, voluntary and involuntary context switches, process CPU ms, exit code and SHA256 digests of both complete output streams. Peak summaries use the median process high water mark. See scores.jsonl. The .verify files include separate checked-file inventories. All 54 FastAPI and 144 Gradio paths, exits and diagnostics matched at both thread counts. The .missing files list projects outside each comparison. No expression type dump was made for this replay. All 91 project library tests passed. Test compilation alone lowered the semantic crate's optimization level.
