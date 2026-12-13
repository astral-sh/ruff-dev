# Independent native timing of PR #113

The [collection specialization change](https://github.com/astral-sh/ruff-dev/pull/113) avoids solving equivalent promoted bounds in separate literals. The [primary comparison](../README.md) qualified on instructions. These are separate, uninstrumented full checks on a Xeon Platinum 8573C. The original four-thread wall score was −0.75%. These additional batches show substantial runner and workload dependence.

| yt-dlp | Threads | Pairs per batch | Batch 1 | Batch 2 | Wall score |
|---|---:|---:|---:|---:|---:|
| Frozen | 1 | 10 | 3.94% | 3.20% | 3.20% |
| Frozen | 4 | 10 | 8.18% | 11.35% | 8.18% |
| Frozen, longer repeat | 4 | 24 | 7.00% | 5.70% | 5.70% |
| 2026.12.12 | 1 | 12 | 1.59% | 2.41% | 1.59% |
| 2026.12.12 | 4 | 12 | −1.09% | −0.60% | −1.09% |

Positive values mean less wall time. Each batch reports one minus the median paired candidate/main ratio, as a percentage. The score takes the smaller reduction. The four-thread speedup on this runner does not extend to the release. The longer frozen batches had median absolute deviations of 6.18 and 3.84 percentage points. Their peak RSS changes were +510 and +1,436 KiB (+0.154% and +0.433%). Each comparison covered 1,044 paths. Path, exit and output digests matched between builds.

## Recompute

[Summary](summary.csv) · [Raw data and workload freeze](timings.json.gz)

```sh
gzip -dc timings.json.gz > timings.json
python verify.py | diff -u summary.csv -
```

Each row in the raw data stores main then candidate regardless of launch order. Each observation holds elapsed milliseconds, peak RSS in KiB, exit status, SHA-256 of combined stdout and stderr, process CPU milliseconds, voluntary and involuntary context switches. The warmup pair is excluded. The runner waited for each child with `wait4` and hashed its output after timing. A separate check used type-checking debug logs to compare sorted paths.

## Rerun

Build main `91da9cefa4ea5c9582a03ee75846139db9425e34` and the same tree with the [three-file change](https://github.com/astral-sh/ruff-dev/compare/91da9cefa4ea5c9582a03ee75846139db9425e34...9741d4b1a26a0e985f3062b5f250f2729dd49b72). The applied diff was checked against the public patch, with stable patch ID `80f401f7569624c2e67db1858e766a7d7507ce85`. For each build use the same Rust 1.98.0 release profile and mirror configuration.

```sh
CARGO_PROFILE_RELEASE_LTO=off CARGO_INCREMENTAL=1 cargo +1.98.0 --config ~/.cargo/config.toml build --locked -p ty --release
```

Use an isolated workspace. Save the binaries as `/tmp/irisb` (main) and `/tmp/iris113` (candidate). The main rebuild used in the longer and current comparisons, `/tmp/firb`, was byte-identical to `/tmp/irisb`. SHA-256s are in the raw file. Check out [yt-dlp](https://github.com/yt-dlp/yt-dlp) at frozen `78bf75243d089eaa8b827de6f56e8f8816917c4d` in `/workspace/proj/yt-dlp` and tag `2026.12.12` (`86991dfea6bcfd83eb25c29579026f60460aed13`) in `/tmp/fcurrentyt`. Both use the same Python 3.12.14 virtual environment. Each checkout runs `ty check --python .venv yt_dlp` with `TY_MAX_PARALLELISM` and `RAYON_NUM_THREADS` both set to the thread count. The scripts take the paths from the [pinned manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). Save it at `/tmp/manifest`.

```sh
python -c 'import json; print(*json.load(open("timings.json"))["freeze"]["frozen"]["packages"], sep="\n")' > pins.txt
uv venv --python 3.12.14 /workspace/proj/yt-dlp/.venv
uv pip sync --python /workspace/proj/yt-dlp/.venv pins.txt
ln -s /workspace/proj/yt-dlp/.venv /tmp/fcurrentyt/.venv
cp /tmp/irisb /tmp/firb
for script in ib frep fcur; do
  python "$script.py" verify iris113 yt-dlp
done
for batch in 1 2; do python ib.py 10 iris113 yt-dlp; done
for batch in 1 2; do python frep.py 24 iris113 yt-dlp; done
for batch in 1 2; do python fcur.py 12 iris113 yt-dlp; done
```

Use a quiet machine and a fresh CLI for each observation. The scripts start the baseline first on even zero-based pair indices and the candidate first on odd ones. The raw data preserves measurements from the original separate runs. The scripts and table are archived outside the PR diff.
