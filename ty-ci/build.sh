#!/bin/bash
set -eu
source /workspace/ty-env.sh
cd /workspace/ov/src
export CARGO_PROFILE_RELEASE_LTO=off CARGO_INCREMENTAL=0
(rustc +1.98.0 -Vv; uname -sr; lscpu |grep 'Model name'; git rev-parse HEAD) >../proof/compiler
cargo +1.98.0 --config ~/.cargo/config.toml build --locked --offline --release -p ty >/workspace/ov/buildbase 2>&1
cp target/release/ty ../base
git apply ../proof/candidate.patch
cargo +1.98.0 --config ~/.cargo/config.toml build --locked --offline --release -p ty >/workspace/ov/buildpatch 2>&1
cp target/release/ty ../v6bin
cd ..; sha256sum base v6bin proof/candidate.patch > proof/hashes
