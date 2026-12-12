# Pydantic after skipping redundant comparisons in tagged unions

After a key membership test, a TypedDict may be intersected with a schema requiring a single read-only field of type `object`. This restriction preserves conflicts between existing literal tags. The [measured patch](key-presence.patch) recognizes that shape and uses the existing tag check to avoid more expensive comparisons.

| Pydantic | Pairs per batch | Time saved, 4 threads | Time saved, 1 thread | Instructions saved, 1 thread | Peak RSS change, 4 threads |
|---|---:|---:|---:|---:|---:|
| 2.12.5 | 32 | 7.88% | 3.34% | 7.11% | −3.69 to −3.52 MiB (−2.81 to −2.68%) |
| 2.13.4 | 64 | 9.37% | 3.16% | 7.06% | −3.39 to −3.28 MiB (−2.57 to −2.48%) |

These are two older releases with the relevant schema traversal in Python. Separate measurements on 2.14.4 found about 0.17% more instructions. One single-thread trial with link-time optimization off was about 3% slower. A synthetic union with broad tags used about 5% more instructions. The data here cover only the two versions in the table.

## Inspect the measurements

[Raw pairs](pairs.csv) and [summary](summary.csv) use the same version, batch and thread count. A is the unmodified baseline and B is the candidate. Pair zero warms both binaries and is excluded. The second batch reverses both thread order and initial measured process order. Both binaries ran via a hard link at the same path. Timing runs from process launch through exit, excluding setup, linking and output verification. Linux `wait4` supplies peak RSS, CPU time and context switches.

Time saved is 100 times one minus the median paired B/A ratio. The table uses the smaller reduction across two batches. In the summary, `mad_pp` measures median absolute deviation of paired ratios in percentage points. The 95% intervals use 4,000 bootstrap resamples of adjacent AB/BA blocks. For 2.12.5 at four threads, the second interval extends below 5%. RSS changes compare batch medians. Instructions come from a separate whole-process Cachegrind run in ABBA order. A static x86-64 loop of one million decrement/branch pairs plus four setup and exit instructions returned exactly 2,000,004 instructions.

[Environment and verification records](freeze.json) include the checked paths, CLI, Python packages, source revisions, executable hashes and raw instruction counts. All releases here check the 105 files under `pydantic` in the [CLI benchmark manifest](https://github.com/lolpack/type_coverage_py/blob/b1f86865f4730d34c867f4b7447dd355b00ac710/typecheck_benchmark/install_envs.json). Both versions report diagnostics and exit with status 1. Every observation had the same status and output digest as its version's verification run. These two constant fields are stored once per version. The file digest covers the sorted, NUL-separated absolute paths in the original checkout.

Run `python replay.py` to recompute both reductions, dispersion and peak memory from these files. It also checks the patch and file-list digests.

## Repeat the checks

The original runner used Linux x86-64 on a Xeon Platinum 8573C, Rust 1.98.0, LLVM 22.1.8, CPython 3.12.14, uv 0.12.19 and Valgrind 3.24.0. Both builds used the default release profile with fat LTO and the same allocator. The test build disabled LTO. It passed 586 library and 1,328 Markdown tests with 35 ignored.

From this directory, run the following in Bash on an idle machine with those tools installed. The replay script adapts the original harness for a fresh directory, checks the files and complete output and prints instruction counts separately. The saved-data verification was rerun after converting the raw records to CSV. The portable harness was not timed again.

```bash
set -eu
evidence="$PWD"
work=$(mktemp -d)
git clone https://github.com/astral-sh/ruff "$work/ruff"
cd "$work/ruff"
git checkout aa767877ceec82cce3b8359929443b0496303934
cargo +1.98.0 build --locked --release -p ty -j2
cp target/release/ty "$work/base"
git apply "$evidence/key-presence.patch"
cargo +1.98.0 build --locked --release -p ty -j2
cp target/release/ty "$work/candidate"
CARGO_PROFILE_RELEASE_LTO=off cargo +1.98.0 test --locked --release -p ty_python_semantic --lib --test mdtest -- --test-threads=2
cd "$evidence"
git clone https://github.com/pydantic/pydantic "$work/pydantic"
uv --no-config venv --python 3.12.14 "$work/pydantic/.venv"
for version in 2.12.5 2.13.4
do
    git -C "$work/pydantic" checkout "v$version"
    python -c 'import json,sys; print(*json.load(open("freeze.json"))[sys.argv[1]]["packages"],sep="\n")' "$version" > "$work/requirements.txt"
    uv --no-config pip sync --python "$work/pydantic/.venv/bin/python" "$work/requirements.txt"
    python replay.py "$version" "$work" > "$work/$version.csv"
done
echo "$work"
```
