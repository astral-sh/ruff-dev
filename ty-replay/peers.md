# Additional default release screens

Boto3 improved 2.48% and 2.46% at four threads in the larger confirmation. Wheel slowed by 2.12% and 3.56%. Neither meets the 5% improvement criterion here. The largest increase in median peak memory in the twelve-project screen was 1.14% on Markitdown.

These smaller batches report individual workload results for the twelve
other projects where the import rule can trigger at four threads. Together
with FastAPI they cover all thirteen eligible projects on this thread
count. The rule has no effect on the order of work at one thread. See
the [FastAPI report](README.md) for the compiler, commands, freeze,
measurement details and the forty omitted projects.

Two batches per project and thread count use the same procedure as the
fixed-location default release comparison. None of the following numbers
is a suite result. A negative reduction is a slowdown. The variability
of these small samples can exceed the apparent effect. The CSV gives
order-specific reductions and absolute medians in addition to the
simplified table here. Native full stdout, stderr, exit status and file
multisets agreed between executables.

```sh
export UV_NO_CONFIG=1 UV_CACHE_DIR=/tmp/uv
python measure_fat.py bundledfat 10 24 aiohttp black httpcore requests boto3 typer jinja uvicorn markitdown flask httpx wheel >peers.jsonl
python summary.py <peers.jsonl >peers.csv
python ci.py <peers.jsonl >peers.ci
python render.py peers.csv
```

Among the four-thread screens, Boto3 showed the largest reduction in its
weaker batch. Wheel showed the largest slowdown in its less adverse
batch. A separate comparison rechecks those two directions on the same
executables. Its placement procedure is identical to the FastAPI
crossover. See the following pairs and their separate whole-process
instruction checks.

```sh
python cross.py bundledfat 32 192 boto3 wheel >confirm.jsonl
python summary.py <confirm.jsonl >confirm.csv
python ci.py <confirm.jsonl >confirm.ci
REF=peers python irfat.py bundledfat boto3
REF=peers python irfat.py bundledfat wheel
```

Boto3's largest file s3/inject.py imports from the promoted s3/transfer.py.
Wheel's largest file imports from both a promoted module and a deferred
one. These rankings show that a bundled stub hint can incidentally
promote dependencies of the largest file. They do not identify the
cause of any speedup or regression.

After the first screen, 227 tests passed on the exact bundled patch using
`CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 test --release --locked -p ty --test cli`.
The timing builds use default fat LTO. A short script computed
preliminary summaries during the final aiohttp one-thread screen.
No timing overlapped builds, other benchmarks or dependency setup.

| Data | Project | Threads | Pairs per batch | Wall reductions (%) | Score (%) | MAD (pp) | Median peak change (KiB) | Peak change (%) |
|---|---|---:|---:|---|---:|---|---|---|
 | peers | aiohttp | 1 | 10 | -0.012 / 3.812 | -0.012 | 6.514 / 4.246 | 242.0 / 154.0 | 0.23 / 0.146 |
 | peers | aiohttp | 4 | 24 | 0.189 / 0.665 | 0.189 | 3.377 / 4.05 | -190.0 / -216.0 | -0.17 / -0.194 |
 | peers | black | 1 | 10 | -0.214 / -4.397 | -4.397 | 3.749 / 3.133 | -22.0 / -50.0 | -0.022 / -0.051 |
 | peers | black | 4 | 24 | 2.402 / 2.019 | 2.019 | 3.739 / 5.108 | -112.0 / -596.0 | -0.105 / -0.559 |
 | peers | httpcore | 1 | 10 | -0.323 / 0.582 | -0.323 | 0.895 / 1.575 | 10.0 / -126.0 | 0.019 / -0.24 |
 | peers | httpcore | 4 | 24 | -0.116 / 0.096 | -0.116 | 2.686 / 3.91 | -64.0 / -34.0 | -0.109 / -0.058 |
 | peers | requests | 1 | 10 | 0.719 / 0.586 | 0.586 | 0.884 / 1.783 | -20.0 / 8.0 | -0.033 / 0.013 |
 | peers | requests | 4 | 24 | -0.994 / -1.454 | -1.454 | 3.1 / 2.934 | 18.0 / 284.0 | 0.027 / 0.424 |
 | peers | boto3 | 1 | 10 | 0.359 / -0.29 | -0.29 | 1.704 / 1.618 | 84.0 / -6.0 | 0.147 / -0.01 |
 | peers | boto3 | 4 | 24 | 4.098 / 5.288 | 4.098 | 4.324 / 5.616 | -68.0 / 68.0 | -0.109 / 0.109 |
 | peers | typer | 1 | 10 | 0.196 / -0.963 | -0.963 | 5.243 / 2.023 | 64.0 / 142.0 | 0.085 / 0.189 |
 | peers | typer | 4 | 24 | -2.324 / -4.635 | -4.635 | 4.623 / 4.563 | 84.0 / 162.0 | 0.102 / 0.198 |
 | peers | jinja | 1 | 10 | -4.953 / -1.665 | -4.953 | 4.95 / 3.333 | -34.0 / -50.0 | -0.041 / -0.06 |
 | peers | jinja | 4 | 24 | -1.376 / 4.496 | -1.376 | 7.336 / 1.999 | 218.0 / 218.0 | 0.244 / 0.244 |
 | peers | uvicorn | 1 | 10 | 0.1 / -0.548 | -0.548 | 1.068 / 0.626 | 14.0 / 140.0 | 0.022 / 0.221 |
 | peers | uvicorn | 4 | 24 | -3.946 / 0.456 | -3.946 | 5.854 / 1.846 | -282.0 / 182.0 | -0.404 / 0.261 |
 | peers | markitdown | 1 | 10 | -0.903 / 0.809 | -0.903 | 1.429 / 1.484 | 120.0 / -28.0 | 0.186 / -0.043 |
 | peers | markitdown | 4 | 24 | -1.72 / -0.247 | -1.72 | 4.273 / 3.017 | 260.0 / 842.0 | 0.352 / 1.144 |
 | peers | flask | 1 | 10 | 0.577 / -0.488 | -0.488 | 2.306 / 1.223 | 122.0 / 160.0 | 0.151 / 0.198 |
 | peers | flask | 4 | 24 | -2.359 / -1.811 | -2.359 | 7.942 / 5.463 | -182.0 / -368.0 | -0.208 / -0.421 |
 | peers | httpx | 1 | 10 | -0.054 / -0.05 | -0.054 | 1.561 / 0.517 | 194.0 / 202.0 | 0.303 / 0.316 |
 | peers | httpx | 4 | 24 | -1.081 / -0.385 | -1.081 | 3.749 / 5.081 | -32.0 / 74.0 | -0.046 / 0.107 |
 | peers | wheel | 1 | 10 | 0.292 / -0.48 | -0.48 | 1.173 / 1.359 | 206.0 / 242.0 | 0.397 / 0.466 |
 | peers | wheel | 4 | 24 | -3.146 / -3.129 | -3.146 | 4.49 / 2.382 | -128.0 / -38.0 | -0.22 / -0.065 |
 | confirm | boto3 | 1 | 32 | 0.452 / -0.053 | -0.053 | 0.73 / 1.689 | 10.0 / 110.0 | 0.017 / 0.192 |
 | confirm | boto3 | 4 | 192 | 2.479 / 2.46 | 2.46 | 4.084 / 3.9 | 2.0 / 60.0 | 0.003 / 0.096 |
 | confirm | wheel | 1 | 32 | 0.235 / 0.204 | 0.204 | 0.753 / 0.598 | 88.0 / 42.0 | 0.169 / 0.081 |
 | confirm | wheel | 4 | 192 | -2.119 / -3.558 | -3.558 | 4.221 / 4.133 | 70.0 / 6.0 | 0.121 / 0.01 |

boto3 Cachegrind 3.24.0 instruction reductions at four threads were -0.198% and -0.092%. These counts are separate from the wall score.

wheel Cachegrind 3.24.0 instruction reductions at four threads were -0.177% and 0.108%. These counts are separate from the wall score.
