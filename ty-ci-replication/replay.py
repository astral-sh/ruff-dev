"""Recreate a project checkout and its dependencies from the recorded freeze."""
import json
import os
from pathlib import Path
import subprocess
import sys

repos = {p["github_url"].split("/")[-1]: p["github_url"]
         for p in json.loads(Path("/tmp/pop/manifest").read_text())["packages"]}
os.environ.setdefault("UV_CACHE_DIR", "/tmp/pop/uv")
os.environ.setdefault("UV_NO_CONFIG", "1")
os.environ.setdefault("UV_TORCH_BACKEND", "cpu")
os.environ.setdefault("CC", "gcc")
os.environ.setdefault("LDSHARED", "gcc -shared")

for project in map(json.loads, Path("/tmp/pop/freeze").read_text().splitlines()):
    name = project["name"]
    if sys.argv[1:] and name not in sys.argv[1:]:
        continue
    root = Path("/workspace/proj", name)
    root.mkdir(parents=True, exist_ok=False)
    def run(*args):
        subprocess.run(args, cwd=root, check=True)
    run("git", "init")
    run("git", "fetch", "--depth=1", repos[name], project["git"])
    run("git", "switch", "--detach", "FETCH_HEAD")
    run("uv", "venv", "--python", sys.executable, ".venv")
    requirements = root / ".venv" / "requirements.txt"
    requirements.write_text("\n".join(project["packages"]) + "\n")
    run("uv", "pip", "install", "--no-deps", "--python", ".venv", "-r", requirements)
