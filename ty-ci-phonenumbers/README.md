# Independent verification of the data module optimization

This is the supplemental phonenumbers workload outside the 53-project CLI benchmark. It checks the 616-file tree in release v9.0.45. The earlier revision of [draft #112](https://github.com/astral-sh/ruff-dev/pull/112) was withdrawn because removing unread key bindings changed a loop-header inference. The revision tested here skips bindings only for a final dictionary assignment in a module otherwise containing only imports and string literals.

Run the following in an empty directory containing these scripts, using Bash. The runner used CPython 3.12.14 from uv with an empty virtual environment for phonenumbers. Cargo used the runner's configured mirror. See `versions.txt` and `guard112-digests` for toolchain and binary details.

```sh
git clone https://github.com/astral-sh/ruff-dev ruff
git -C ruff fetch origin 91da9cefa4ea5c9582a03ee75846139db9425e34 cd51aa4453bfdad16b70bee0652dc509b7ce8e60
git -C ruff checkout --detach 91da9cefa4ea5c9582a03ee75846139db9425e34
git -C ruff diff --abbrev=10 91da9cefa4ea5c9582a03ee75846139db9425e34 cd51aa4453bfdad16b70bee0652dc509b7ce8e60 -- crates/ty_python_core/src/{builder,lib}.rs >guard112.patch
sha256sum guard112.patch
git clone -b v9.0.45 --depth=1 https://github.com/daviddrysdale/python-phonenumbers proj/phones
test "$(git -C proj/phones rev-parse HEAD)" = ed058eee712497dbc3e01f3ccd23893e7590406f
python3.12 -m venv --without-pip proj/phones/.venv
build() {
    (cd ruff && CARGO_PROFILE_RELEASE_LTO=off CARGO_TARGET_DIR=../target cargo +1.98.0 build --locked -p ty --release)
    cp target/release/ty "$1"
}
build off
git -C ruff apply ../guard112.patch
mkdir sr112
cp ruff/crates/ty_python_core/src/{builder,lib}.rs sr112/
build guard112
(cd ruff && CARGO_PROFILE_DEV_DEBUG=0 cargo +1.98.0 test --locked -p ty_python_core --lib)
python census112.py >census112.txt
bash guardrun
```

The census includes string keys nested in eligible dictionary assignments. The safety check compares both complete output streams and status for eight loop sizes around the precision cutoff, reachability arena saturation through 281 short-circuit assignments and deletions, an imported table, unpacks, a conditional expression, a comprehension and a mapping pattern. Both builds must reveal the two different expected types for distinct loop sizes.

`bench112.py` warms both binaries before each batch and alternates fresh baseline/candidate and candidate/baseline processes. Columns include seconds through process exit and native peak RSS (KiB) from Linux wait4. Pair −1 and the audit runs are excluded from scoring. Only the audit logs checked paths, in separate processes. Output streams are unfiltered. The median paired candidate/baseline ratio determines the percentage reduction per batch. The less favorable batch determines the wall score. MAD is the median absolute deviation of paired ratios in percentage points. Median RSS changes are candidate minus baseline. All timed processes launch from the project root with both TY_MAX_PARALLELISM and RAYON_NUM_THREADS set to the reported count.
