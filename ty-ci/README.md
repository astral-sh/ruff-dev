# Starting expensive files earlier

This is supporting evidence for the draft that prioritizes files with many occurrences of `await `. It also records an alternative that prioritizes repeated local assignments. Both methods start FastAPI’s `dependencies/utils.py` and `telemetry/_asgi.py` alongside `routing.py`. The alternative favors `applications.py` over `telemetry/_runtime.py`. An independent review found that 19 of the 23 apparent repeated assignments in `applications.py` were in examples in docstrings. Excluding these would give the same first four files as the simpler await heuristic. The alternative also needs a hash set and inspects more source. I recommend only the await proposal.

## FastAPI results

Results compare each patch separately with unmodified astral-sh/ruff at aa767877ceec82cce3b8359929443b0496303934. The runner is a shared Linux VM, Xeon Platinum 8573C, CPU quota of four. Rust 1.100.0 locked release with LTO off, no allocator changes. Scores are for the full [FastAPI](https://github.com/fastapi/fastapi) workload db70c3c1, four threads. Each is the smaller of the two batch reductions. No suite-wide benefit is claimed.

| Patch | Pairs per batch | Reductions | Score | Median process peak RSS changes |
|---|---:|---:|---:|---:|
| Repeated assignments | 128 | 7.20%, 8.12% | 7.20% | −378, −520 KiB (−0.37%, −0.51%) |
| Await | 160 | 8.20%, 4.25% | 4.25% | +1,048, +1,210 KiB (+1.02%, +1.18%) |
| Await | 640 | 7.25%, 5.52% | 5.52% | +998, +1,052 KiB (+0.97%, +1.03%) |

The last two batches were specified in advance to match other 640-pair studies. All warmups, batches and outliers are retained. In two other Rust 1.98.0 LTO-off studies, repeated assignments scored 3.45% and 6.80% on FastAPI with four threads. A subsequent independent Rust 1.100.1 default release study of the assignment alternative scored 4.44% (4.44%, 7.94% in two 320-pair batches). Its direct comparison with await on that runner favored assignments by 1.41% and 0.63%, with both intervals spanning zero. Those results are summaries only. The archive here covers this runner.

[timings.csv](timings.csv) includes all batches and the one-thread controls, which bypass both changes. It also shows regressions from a six-project screen, median peak RSS, median paired-ratio reductions, ratio MAD and 95% bootstrap intervals over successive ABBA blocks. [strata.csv](strata.csv) splits results by order and gives maximum process peaks, changes in CPU time and CPU time per wall second. The machine was otherwise idle locally during timing. Shared host variability is considerable. There were fewer voluntary context switches. Neither change reduces instructions materially. Four-thread FastAPI Cachegrind 3.24.0 Ir changed by −0.005% and +0.024% with await, and +0.34% and +0.33% with assignments. It serializes guest threads. Calibration against a known 100,004-instruction assembly loop passed.

## Gradio results

Independent follow-up on the await patch and the same runner using Gradio cd7056ea. Both threads checked the same 144 files with the same full diagnostic output and status 1. Adjacent pairs and conditions match the FastAPI runs.

| Threads | Pairs per batch | Reductions | Score | Median process peak RSS changes |
|---|---:|---:|---:|---:|
| 4 | 48 | 7.11%, 6.93% | 6.93% | −446, −522 KiB (−0.17%, −0.20%) |
| 1 | 10 | −2.63%, −7.49% | −7.49% | −88, −176 KiB (−0.04%, −0.07%) |
| 1 | 24 | 0.17%, 1.97% | 0.17% | −124, −202 KiB (−0.05%, −0.08%) |

Both four-thread bootstrap intervals span zero. The median paired CPU utilization increased 6.85% and 6.90%. Although the one-thread check bypasses the changed scheduler, it showed apparent regressions. I specified a follow-up one-thread comparison of 24 pairs per batch to check for persistent slowdowns. The initial slowdowns did not repeat. Both one-thread studies have wide intervals.

See [gradio.csv](gradio.csv) and [gradio-strata.csv](gradio-strata.csv) for absolute wall and native peak memory by batch, ratio variability and order effects. Unpack [gradio.tar.xz](gradio.tar.xz) under /tmp alongside the main archive below. After building both executables and replaying the same freeze, run `bash runG` and `bash runH`. Raw JSON lines g1/g2 and h1/h2 follow the format described below.

## Validity and memory

FastAPI yielded identical sets of 54 files, status 1 and full diagnostics across all runs. I ran 386 ty and ty_project tests on each production diff, with two ignored. The additional assignment tests in tested.patch passed and the CLI was byte-identical. The original benchmarked await diff is async.patch. See the draft PR itself for the full await audit.

[corpus.csv](corpus.csv) covers only the alternative. It lists absolute KiB and relative changes in peak RSS for each of the 53 projects. Both thread counts checked 40,436 files, with no missing workloads or changed exit codes. The highest increases were +324 KiB (+0.50%) for MarkItDown with one thread and +1,704 KiB (+1.40%) for Cryptography with four. These are singleton uninstrumented full checks for RSS and output, separate from file traces. Audits overlapped ancillary test builds and counting. No audit timings contribute to scores.

Django with four threads was the only output difference. In related_lookups.py:75,84 an inherited list can depend on its own narrowed element type. In query.py:996,2255 the select tuple is rebuilt from its own elements and later extended. Cycle recovery can include Unknown alongside Divergent or a repeated Divergent. The same 909 files in different CLI argument orders on single-threaded main reproduced all three complete outputs with the same exit status. Sorted order produced the native baseline and traced candidate output. Shuffling with seed 2 produced the traced baseline output and seed 7 the native candidate output. Run repro_public.py to regenerate the entire outputs on baseline and verify their recorded hashes.

## Reproduce

Use CPython 3.12.14 and uv 0.12.19. The freeze, replay, benchmark and table scripts are based on the public [evidence for #99](https://github.com/astral-sh/ruff-dev/tree/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci). The installed revisions, Python version, packages and paths of all 53 workloads match that freeze byte-for-byte. Install gcc for Salt. Clone the evidence branch and run these commands in its ty-ci directory on a clean runner.

```sh
cat result.tar.xz.* >result.tar.xz
sha256sum -c SHA256
tar xJf result.tar.xz -C /tmp
git clone https://github.com/astral-sh/ruff /workspace/ruff
cd /workspace/ruff
git checkout aa767877ceec82cce3b8359929443b0496303934
export CARGO_PROFILE_RELEASE_LTO=off
cargo +1.100.0 build --locked --release -p ty
cp target/release/ty /tmp/base
for patch in async assign
do
  git apply /tmp/$patch.patch
  cargo +1.100.0 build --locked --release -p ty
  cp target/release/ty /tmp/$patch
  cargo +1.100.0 test --locked --release -p ty -p ty_project
  git apply -R /tmp/$patch.patch
done
cd /tmp
python replay.py
UV_NO_CONFIG=1 python bench.py freeze any $(ls /workspace/proj) >full
cmp freeze full
bash screen
bash confirm_fastapi
bash runA
bash runF
CHECK_THREADS=1 xargs -P4 -n1 python audit.py <order >auditassign1
CHECK_THREADS=4 xargs -n1 python audit.py <order >auditassign4
python report.py
python repro_public.py
```

For Ir, extract Debian trixie's valgrind_3.24.0-3_amd64.deb under /tmp/vg, then run `gcc -nostdlib -static asm.s -o asm`, `bash count ./asm` and `python irfast.py fastapi 4 async`. Full instruction checks were compared with native output. No profiler was used for memory or wall time.

Raw paired JSON lines s1/s2 are the assignment screen, r1/r2 its confirmation, a1/a2 and f1/f2 the two independent await studies. Both binaries warm up in each batch. The pre-timing hard link swaps the executable at an identical invocation path. Each stored pair lists the baseline first regardless of execution order. Fields are elapsed ms, peak RSS KiB from wait4, exit status, SHA-256 of combined full stdout and stderr, CPU ms, voluntary and involuntary context switches. TY_LOG debug runs to verify file sets are separate. The steal files record /proc/stat before and after each batch. Generate the tables with `python table.py s1 s2 r1 r2 a1 a2 f1 f2` and `python stratify.py s1 s2 r1 r2 a1 a2 f1 f2`.
