# Executable placement and variability on a second Linux runner

Two projects from the [original archive](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md) were checked with and without [the scheduling patch](https://github.com/astral-sh/ruff-dev/pull/99). All 53 Python environments, checkout SHAs and paths reproduced byte-for-byte from that archive. Only Black and HTTPcore are timed here. The compiler was Rust 1.98.0 with the locked default release profile. All 93 ty_project library tests passed. File lists, exit status and full diagnostics matched on both projects at one and four threads.

## Why repeat the measurements?

With fixed executable paths both four-thread scores were above 12%. In a separate control experiment interleaved with another scheduling trial, a fresh copy of the **same unmodified binary** appeared 7.73% and 7.94% faster on Black, with 848 and 900 KiB higher median peak RSS. That raised doubts about the fixed-path scores. The control pairs are in `copy.4.1` and `copy.4.2`. Both filenames were swapped using symlinks. The underlying files stayed in place.

In the follow-up, each batch rotated the contents of three files through all six permutations of main, a copy of main and the candidate. Rewriting, verifying SHA-256 and warming each binary happened outside the timer. Each group of 24 alternating pairs included six additional main-vs-main pairs. Batch two reversed the sequence of permutations. Scores use all 144 candidate pairs per batch, with no adjustment for the 36 control pairs.

| Four-thread workload | Wall reductions | Score | Main-vs-main reductions | Candidate peak RSS Δ |
|---|---|---|---|---|
| Black `6afc958` | −4.85%, +2.45% | −4.85% | −2.94%, −2.00% | +224, +228 KiB (+0.21%, +0.21%) |
| HTTPcore `10a6582` | +5.05%, +2.98% | +2.98% | +7.74%, −0.20% | −438, −448 KiB (−0.75%, −0.76%) |

Neither met the 5% wall-time target on this runner with rotated files. Paired ratios had median absolute deviations of 22–27 percentage points. Voluntary switches nevertheless fell by about a quarter on both workloads. File placement and changes in host load over time could both contribute to the discrepancy. The cause has not been isolated.

## Replay

Use a **fresh disposable runner** with `/tmp` reserved for this experiment. Scripts write to fixed paths, including `/tmp/slot-0`, `/tmp/slot-1` and `/tmp/slot-2`. Follow the original archive's replay instructions to set up `/tmp/manifest`, `/tmp/freeze`, `/tmp/b1.py` and `/tmp/b4.py`, and run `python /tmp/replay.py black httpcore`. To verify a full installation, run `UV_NO_CONFIG=1 python /tmp/b4.py freeze x $(ls /workspace/proj) | cmp /tmp/freeze -`.

Build `aa767877ceec82cce3b8359929443b0496303934` and the same revision with the original archive's `c4.patch` in separate clean checkouts. Run `cargo +1.98.0 build --locked --release -p ty`, copying `target/release/ty` to `/tmp/base` and `/tmp/c4` respectively. Test with `cargo +1.98.0 test --locked -p ty_project --lib`. Neither build changed allocator settings.

Download [the supplemental archive](replicate.tar.xz). To inspect the recorded results run

```sh
echo "a814f91a52e58a1ffde4089bd59be16d9b1a413df84f343ba3b48e3de585d5eb  replicate.tar.xz" | sha256sum -c -
mkdir extra
tar -xJf replicate.tar.xz -C extra
cd extra
python summary.py c4-rot.4.[12]
```

To repeat the experiments copy the supplemental Python and shell scripts into `/tmp`. On a quiet machine with CPUs 1–4 available run

```sh
cd /tmp
bash c4.sh
bash rotate.sh c4 black httpcore
python summary.py c4.[14].[12]
python summary.py c4-rot.4.[12]
```

The fixed-path experiment has 128 alternating pairs per batch at four threads and 10 at one. Both experiments wait 100 ms between four-thread processes, outside the timer. One-thread runs wait 20 ms. One-thread scores were +1.23% and +4.99% respectively. That code path bypasses this optimization.

The raw JSON stores each pair in baseline then candidate order regardless of launch order. Each sample holds wall time in ms, native peak RSS in KiB, exit code, SHA-256 of full output, user plus system CPU time in ms, voluntary switches and involuntary switches. RSS comes from Linux `wait4` without instrumentation. Positive wall reductions indicate faster checks. Positive RSS changes indicate higher memory use. CSV columns `p05` and `p95` are percentiles across 2,000 bootstrap draws of adjacent AB/BA blocks.
