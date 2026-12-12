set -e
. ty-env.sh
cd ruff
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
if ! test -f ../base; then
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty ../base
fi
git apply ../106.diff
cargo +1.98.0 build --release --locked -p ty
cp target/release/ty ../cand
