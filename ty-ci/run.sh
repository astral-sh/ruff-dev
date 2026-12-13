#!/bin/bash
set -eu
cd /workspace/proj/numpy
d=/workspace/ov
out="$d/proof"
unset TY_LOG
{ git rev-parse HEAD; git status --short; .venv/bin/python -VV; UV_CACHE_DIR=/tmp/ovuv UV_NO_CONFIG=1 uv pip freeze --python .venv/bin/python; } >"$out/python"
for t in 4 1; do
    for b in 0 1 2; do
        n=10
        if [ "$b" = 0 ]; then n=0; fi
        date -u >> "$out/dates"
        taskset -c 1-4 python3 "$out/bench.py" "$d/base" "$d/v6bin" "$t" "$n" >"$out/t${t}b$b"
    done
done
date -u >> "$out/dates"
cd /workspace/ov/stable
git rev-parse HEAD >"$out/stable"
for t in 1 4;do
    taskset -c 1-4 python3 "$out/bench.py" "$d/base" "$d/v6bin" "$t" 0 >"$out/stable-t${t}b0"
done
for b in 1 2; do
    taskset -c 1-4 python3 "$out/bench.py" "$d/base" "$d/v6bin" 4 10 >"$out/stable-t4b$b"
    date -u >>"$out/dates"
done
