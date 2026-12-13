# Dictionary-key binding guard for ty

These measurements cover the repaired version of [draft #112](https://github.com/astral-sh/ruff-dev/pull/112). They compare two builds of [91da9ce](https://github.com/astral-sh/ruff/commit/91da9cefa4ea5c9582a03ee75846139db9425e34), one unchanged, the other with the dictionary-key binding change and its guard for the final assignment in a data module. The implementation and regression tests live on the draft branch.

## Reproducibility

The exact candidate is [cd51aa44](https://github.com/astral-sh/ruff-dev/commit/cd51aa4453bfdad16b70bee0652dc509b7ce8e60). The scripts replay.py and bench.py come from the earlier frozen benchmark archive linked below. phonebench.py adapts that harness to the installed package.

The manifest and 53 frozen environments match the [previous workload archive](https://github.com/astral-sh/ruff-dev/blob/ba2446ce4dfd29149e4e7ec93e59d1920f212226/ty-ci/README.md). The `freeze` file records Git commits, check arguments, interpreters and installed packages. The supplemental package is the PyPI wheel phonenumbers 9.0.45. It has no mandatory dependencies.

Extract the archive into a clean `/tmp`. The scripts assume a checkout at `/workspace/ruff`, the project clones at `/workspace/proj` and a CPython 3.12.14 environment. Use the same Cargo configuration for both builds. The runner sourced `/workspace/ty-env.sh` and used Rust 1.98.0 with LTO disabled in both builds. Allocator settings are the repository defaults.

```sh
cd /workspace/ruff
git checkout --detach 91da9cefa4ea5c9582a03ee75846139db9425e34
build() {
    CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 --config ~/.cargo/config.toml build --locked -p ty --release
    cp target/release/ty /tmp/"$1"
}
build base
git fetch https://github.com/astral-sh/ruff-dev.git cd51aa4453bfdad16b70bee0652dc509b7ce8e60
git diff HEAD FETCH_HEAD -- crates/ty_python_core/src/{builder,lib}.rs | git apply
sha256sum crates/ty_python_core/src/{builder,lib}.rs
build fix
cargo +1.98.0 --config ~/.cargo/config.toml test --locked -p ty_python_core -p ty_python_semantic --lib --test mdtest
cd /tmp
python replay.py
UV_NO_CONFIG=1 python bench.py freeze base $(cut -d '"' -f4 freeze) >local
cmp freeze local
uv pip install --target=/tmp/phones phonenumbers==9.0.45
python phonebench.py verify fix phonenumbers >fix.verify
python phonebench.py 10 fix phonenumbers >fix.1
python phonebench.py 10 fix phonenumbers >fix.2
python results.py fix
```

The modified files' SHA-256 hashes are

```
7c606f8c3e78ba07ea90c662c746d65c313b35365a29978ba12cba43e809446d  builder.rs
3f29181883d870618c011c47e1695aa7dfd231642aee8599e497c69e3249eec2  lib.rs
```

## Measurements

`phone.json` records full process results, including warmups, for 10 alternating pairs per batch, with one and four threads separately. Each pair is recorded as [baseline, patch] even when run in reverse order. Each observation gives milliseconds, peak RSS in KiB, status, combined output SHA-256, CPU milliseconds, voluntary switches and involuntary switches. The percentages give one minus the median paired wall-time ratio. MAD is the median absolute deviation of the ratios in percentage points. The lower of the two reductions is the ty-ci-v2 wall score.

## Frozen corpus

Separate debug passes check the sorted file paths and complete diagnostics. Separate native fresh processes measure peak RSS with `wait4` and capture status and both output streams. Corpus wall times in the raw logs are incidental and have insufficient repetitions for a score.

```sh
python audit.py debug base 14 >a.base
python audit.py debug fix 14 >a.fix
for n in $(cut -d '"' -f4 freeze); do
    python audit.py native base,fix 1 "$n"
    python audit.py native fix,base 4 "$n"
done >native.log
python report.py >rss.csv
```

For changes over 1.5% in either direction, `report.py` prints commands to repeat the observation with two more pairs. After repeats, run it again. The RSS columns give baseline and candidate medians and the absolute and relative changes. `extra.log` contains any additional diagnostic checks. See the accompanying notes for deviations.

## Safety probes

The original draft changed inference in `repro112.py`. Main falls back to `Literal[1] | Unknown` for the loop because the scope exceeds its reachability cutoff. Dropping key bindings under 55 conditionals fell below that cutoff. Keeping all key bindings in modules with compound statements was also insufficient. In `flat112.py`, short-circuit expressions, named expressions and deletes saturate the reachability graph on main. Without the dictionary places it remains precise. The new eligibility check leaves these files alone. It only applies to a dictionary assigned directly to one name in the final statement of a module preceded only by imports and string literals. There are no later merges and no enclosing loop. Subscript and keyword unpacking markers still exclude the whole file, including deferred reads.

Run `python boundary.py` in `/tmp` to reproduce the six checks at each thread count. `boundary.log` gives the return codes, diagnostic hashes and revealed types for both builds.

## Results

This run used a Xeon Platinum 8573C with a four-CPU quota on x86-64 Linux. The [PyPI wheel](https://pypi.org/project/phonenumbers/9.0.45/#files) has SHA-256 `2bfce602d4256317daedaf54749d09c37dca6013f2d35b6c640b763206f93b80`. `countvals.py` counts 319,878 top-level entries and 812,576 keys including nested dictionaries in the 33 eligible data modules.

For phonenumbers, 614 paths, all 31 diagnostics and exit status 1 matched. The scores were **18.39% at one thread and 15.13% at four threads**. This is a supplemental win only.

| Batch | Threads | Median baseline ms | Median patched ms | Paired reduction | MAD (pp) | Median peak change (KiB) | Peak change |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 1 | 9611.2 | 7820.4 | 20.05% | 2.90 | -176010 | -34.49% |
| 1 | 4 | 5226.9 | 4448.4 | 15.13% | 3.16 | -179738 | -39.11% |
| 2 | 1 | 9297.0 | 7471.4 | 18.39% | 2.72 | -176596 | -34.59% |
| 2 | 4 | 5413.1 | 4388.2 | 19.16% | 3.86 | -179136 | -38.99% |

All 53 original workloads matched at each thread count, covering 40,436 files. Ray diagnostics differ by thread count on both builds, but were byte-identical within each comparison. No behavior exceptions. In the repository, 102 core, 587 semantic and 1,328 Markdown tests passed. Another 35 tests were ignored. All six boundary probes agreed at both thread counts.

[Per-project memory](rss.csv) includes absolute and relative changes for both thread counts. This is a memory screen, and most rows use only one pair.
The initial observations for cryptography and markitdown at four threads exceeded the 1.5% screening band. Each has three pairs in the final table. All other project and thread combinations have one. No multi-percent increase persisted in the medians. The raw initial observations are also included.
The largest observed relative increase at 1 worker was uvicorn (+492 KiB, +0.771%).
The largest observed relative increase at 4 workers was wheel (+600 KiB, +1.042%).

[Raw measurements and reproduction scripts](data.tgz)

SHA-256

~~~
8bd36a43a06da57fdaac9fc4df3caa7282d3f67dc9dd8c034055829bcb6e39aa  data.tgz
~~~
