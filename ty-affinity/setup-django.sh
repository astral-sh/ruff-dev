set -eu
mkdir -p proj/django
cd proj/django
git init -q
git fetch --depth 1 https://github.com/django/django f608b2407eb85b6874ba1b80c7fd4967bfef8164
git checkout -q FETCH_HEAD
export UV_CACHE_DIR=/tmp/uv
uv venv -p $(which python) .venv
uv pip install --python .venv asgiref==3.13.0 sqlparse==0.6.1
uv pip freeze --python .venv
.venv/bin/python -VV
