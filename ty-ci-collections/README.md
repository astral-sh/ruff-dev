# Reproducing collection-specialization measurements

[Download the full reproduction archive](./c5.tar.gz) (SHA-256 `8581280cb11c07e2f59efffe660707d80895a7db5857f89afe0c3fa2f970e293`). [Paired timing summaries](./timings.csv), [per-project peak RSS](./rss.csv) and [all native samples](./raw.jsonl) are also available individually.

All commands below start in /workspace on x86-64 Linux. Unpack the companion tarball here. Use CPython 3.12.14, uv 0.12.19 and Rust 1.98.0. Files `compiler`, `host` and `binaries` record the compiler details, CPU and artifact hashes. `commit` records the candidate revision. `build` and `tests` are the runner's commands, including its Cargo mirror. On another machine activate the same Rust toolchain and omit the mirror configuration. Both release builds have LTO off and incremental compilation enabled. All allocator settings are unchanged.

```sh
git clone https://github.com/astral-sh/ruff
git -C ruff checkout 91da9cefa4ea5c9582a03ee75846139db9425e34
bash c5/build
cp fast/release/ty base
git -C ruff fetch https://github.com/astral-sh/ruff-dev "$(cat c5/commit)"
git -C ruff checkout FETCH_HEAD
bash c5/build
cp fast/release/ty candidate5
bash c5/tests
```

## Workloads

`freeze` lists all 53 CLI benchmark projects with exact SHAs, check commands, Python builds and dependencies. It comes from the [frozen workload archive](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md). The manifest is [pinned here](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). `replay.py` adapts the archive's environment replay, and `audit.py` adapts its separate native and debug checks. Use a clean directory.

```sh
cp c5/ready ready
cp c5/{manifest,freeze} /tmp
xargs -P3 -n1 python c5/replay.py <ready
python c5/verify.py
git clone --depth 1 -b 2026.12.12 https://github.com/yt-dlp/yt-dlp proj/yt-new
ln -s ../yt-dlp/.venv proj/yt-new/.venv
git clone --depth 1 -b v3.2.1 https://github.com/holoviz/colorcet proj/colorcet
uv --no-config venv --python 3.12.14 proj/colorcet/.venv
```

The 53 selected manifest entries match the older archive and all check paths match. The two supplementary SHAs are in `yt-new` and `colorcet`. Both yt-dlp versions check `yt_dlp` with identical frozen dependencies. Colorcet uses the default project files with an empty environment. Run checks in each repository root with `--python .venv`.

## Native timings and audit

`measure.sh` appends to `raw` and `scores`. Use new files for a new run. CPU affinity is 1 or 1–4. The timer surrounds fresh process launch through wait4. Combined stdout and stderr are hashed after exit. There are 10 alternating pairs per project and thread count after a discarded warmup. The second batch starts in the opposite order. The reduction uses the median of paired ratios, and the score takes the smaller reduction across batches. `timings.csv` also shows individual medians, range and median absolute deviation of paired ratios, and median peak memory. Timing excludes setup, builds, counters and debug logging.

```sh
mv c5/raw c5/raw.saved
mv c5/scores c5/scores.saved
bash c5/measure.sh
python c5/summary_wall.py
for b in base candidate; do python c5/audit.py "$b"; done > c5/all
python c5/summary.py
```

`all` records native exit and full output hashes, and a second process with TY_LOG enabled for the sorted checked-file hash. `rss.csv` shows native wait4 peak RSS by project in KiB, absolute and relative changes. Single-thread audit jobs could overlap with other checks. Baseline audit records at both thread counts come from an earlier run of the very same baseline binary against these environments. No auditing jobs ran during scored timings. The census is a correctness and memory screen. It does not measure suite-wide wall time.

## Instruction counts

Use stock Debian Valgrind 3.24.0-3 extracted under /workspace/vg. Each single-threaded pair has a separate CPU, with the order reversed on CPU 2. Pairs may overlap. `cg.*` records process-wide Callgrind Ir, exit status and diagnostic hash. `callgrind_check` verifies a difference of exactly 2,000 instructions when adding 1,000 iterations to a two-instruction assembly loop. Callgrind excludes the terminal exit block on this test. Instruction reductions are separate from the wall-time score.

```sh
bash c5/calibrate.sh
bash c5/count.sh 1 base candidate5
bash c5/count.sh 2 candidate5 base
bash c5/setuptools.sh 3 base candidate5
bash c5/setuptools.sh 4 candidate5 base
```

## Mechanism and Django controls

For a separate instrumented build, apply `counters.diff` to `ruff/crates/ty_python_semantic/src/types/infer/builder.rs` after applying c5.patch. Copy the resulting binary to `probe5` and run `bash c5/control.sh`. Counts from single-threaded full checks are in `counters`. REQUEST counts query invocations, MISS counts actual executions and SOLVE includes uncached solves.

Run `bash c5/order.sh` to reproduce the order-sensitive Django cycle on main with the same two files and one thread. `bash c5/django.sh` repeats the full checks and records complete hashes. `django.baseline-prior` contributes ten earlier runs per thread count of the identical baseline. `python c5/full_order.py` confirms that the two binaries visit all 909 files in the same order at one thread. `django.diff` contains the entire single-thread diagnostic difference. The counter build also uses M=INTERN to intern the input and then run the regular uncached solve. M=DISABLE skips interning while still accumulating bounds. Results are in `ablate`. No control build is used for timings, memory measurements or instruction counts.

The additional controls are boto3, Flask and wheel. They are small manifest projects chosen to check for runtime overhead before looking at timings. For memory stress controls run `bash c5/stress.sh candidate5` and `python c5/short.py`. These generated programs measure the effects of large and distinct keys separately from project checks.

Run `python c5/unique8.py` for a higher-entropy synthetic input at the sharing threshold. It constructs disjoint alternating alphabets so that consecutive element promotion does not collapse most bounds. Key retention depends on the number of distinct sequences.


`independent-cachegrind.txt` records a second runner, including both full-check instruction pairs, calibration, compiler, hashes and commands. It used identical production Rust sources with incremental compilation off.


Run `python c5/check.py` on the archived records. This verifies file sets, output and exit hashes, Django outcomes against observed baseline variants, all 28 complete native batches, counter runs and patch identity. For reruns, check every new hash that differs from the archive. The release in `independent-release-ir.txt` is installed as `/workspace/ytrelease` on that runner. Replacing `/workspace/proj/yt-new` with that root in this runner's release output gives the same diagnostic hash. No such normalization was needed or used for any comparisons between binaries. `independent-native.txt` records the corresponding frozen yt-dlp wall timings and peak RSS. `lookups.sh` reverses another two-file check on frozen Django to reproduce an independent baseline cycle in `related_lookups.py`.

An independent memory stress test used unmodified release profile defaults (fat LTO, incremental off). With the two release builds at /tmp/base and /tmp/c5, run these commands from `c5/independent-pressure`. RSS comes only from native checks without memory instrumentation. The separate TY_MEMORY_REPORT processes count interned keys.

```sh
python mktiny.py 5000
python tiny.py c5 > tiny-c5.new
python press.py tiny-c5.new
```

## Comparison with earlier patches

Searched PRs in all states in the three repositories, including closed drafts. Relevant patch differences include the following.

* In astral-sh/ruff, #31089 computes a specialization directly for simple scalar bounds, #30672 recognizes repeated literal classes in one collection, #30592 handles type context and #31729 narrows contextual targets. The shared solve here uses the general specialization builder for uncontextualized literals.
* In astral-sh/ruff-dev, #81 and #87 prune incompatible expected types. #5, #73 and #82 address later writes, which disable sharing here. #67, #80 and #102 cache parameter specialization, call failures and projections of candidate paths, respectively.
* In charliermarsh/ruff-dev, #27 narrows the contextual list targets, #40 shares a retry across union candidates, and #3, #51 and #53 reuse mappings within specialization and promotion. Here the key represents the whole solve and can match separate expressions across files.

Additional independent results are in `independent-release-native.txt` (yt-dlp 2026.12.12) and `independent-setuptools.txt` (original freeze, v84.2.1 and a diagnostic control with generated schema literals removed). The last control changes the input to isolate the cost of those literals. It is excluded from all reported scores. The standalone patch and measurements in `independent-pressure/h.patch` and `h-yt.txt` cover a more restrictive variant which only shares homogeneous bounds. Apply that patch separately to the baseline if reproducing the comparison.
The independent Setuptools record also documents the incremental watch check after an edit to an imported base class.
See also independent-django.txt for a 909-file single-threaded reproducer on the independent runner.
Independent default release profile results for the patch are in independent-fat-yt.txt and independent-fat-trio.txt. The latter also includes a same-binary timing control.

`python c5/reorder.py` confirms that on the primary runner the baseline command `ty check --python .venv django/db/models/sql/query.py django` at one thread also reproduces the full candidate output with the same 909 files. The ordered arguments differ only for this reproduction experiment.

## Follow-up on negative controls

After the primary batches I collected Callgrind pairs for the three smaller projects and ran two additional batches of 25 fresh native pairs at each thread count on Flask. The original scores are unchanged. `flask.summary` reports timings and memory for the additional pairs. Move the existing `flask.raw` and `flask.scores` aside before rerunning.

```sh
bash c5/control-count.sh 1 base candidate5
bash c5/control-count.sh 2 candidate5 base
bash c5/flask-more.sh
python c5/negative.py
```

The source branch has a single commit with the same Git tree as the original three local commits. The local tip was b016a7472455823cb3f717a676dc1edfb256854b, the published tip is 255bb80631f231533da06e7e6e20c10a3430caae, and both have tree eee8a3c5dd3fe99efcd5995dc42fd77c4e44bdc0. `git diff 91da9ce HEAD` for either tree has SHA-256 33f9aea55d39b1a52e553407419d3393c89ef234fb6280d22aea102ed335a49c.
