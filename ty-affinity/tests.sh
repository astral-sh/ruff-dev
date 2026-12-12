. ty-env.sh
cd ruff
CARGO_PROFILE_DEV_DEBUG=0 cargo +1.98.0 test -p ty_project --lib --locked
