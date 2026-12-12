"""Linux replay of fresh ty processes. See README.md for setup."""
import csv
import hashlib
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import sys
import tempfile
import time


here = Path(__file__).resolve().parent
freeze = json.loads((here / "freeze.json").read_text())


def check_saved():
    with (here / "pairs.csv").open() as file:
        data = list(csv.DictReader(file))
    with (here / "summary.csv").open() as file:
        summary = list(csv.DictReader(file))
    assert len(summary) == 8 and len(data) == 392
    for group in summary:
        version, batch, threads = group["version"], group["batch"], group["t"]
        rows = [r for r in data if (r["version"], r["batch"], r["threads"]) == (version, batch, threads)]
        assert [int(r["pair"]) for r in rows] == list(range(freeze[version]["pairs"] + 1))
        rows = rows[1:]
        ratios = [float(r["candidate_ms"]) / float(r["base_ms"]) for r in rows]
        center = median(ratios)
        a, b = [median(int(r[f"{arm}_rss_KiB"]) for r in rows) for arm in ("base", "candidate")]
        results = {
            "reduction_pct": 100 * (1 - center),
            "mad_pp": 100 * median(abs(x - center) for x in ratios),
            "base_KiB": a, "cand_KiB": b, "delta_KiB": b - a, "delta_pct": 100 * (b / a - 1),
        }
        assert all(round(value, 4) == float(group[key]) for key, value in results.items())
        print(version, batch, threads, results)
    for version, spec in freeze.items():
        assert hashlib.sha256((here / "key-presence.patch").read_bytes()).hexdigest() == spec["sha256"]["patch"]
        files = [spec["original_root"] + "/" + path for path in spec["files"]]
        assert hashlib.sha256("\0".join(files).encode()).hexdigest() == spec["validation"]["files"]
        a, b, c, d = spec["instructions_ABBA"]
        print(version, "instruction reductions (%)", 100 * (1 - b / a), 100 * (1 - c / d))


def replay(version, directory):
    spec = freeze[version]
    directory = directory.resolve()
    os.chdir(directory / "pydantic")
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == spec["git"]
    assert subprocess.check_output([".venv/bin/python", "-V"], text=True).strip() == "Python 3.12.14"
    packages = subprocess.check_output(["uv", "--no-config", "pip", "freeze", "--python", ".venv"], text=True)
    assert sorted(packages.splitlines()) == sorted(spec["packages"])
    bins = {"A": directory / "base", "B": directory / "candidate"}
    cmd = spec["cmd"]
    env = dict(os.environ)
    env.pop("TY_LOG", None)
    expected = None
    for threads in (4, 1):
        env.update(TY_MAX_PARALLELISM=str(threads), RAYON_NUM_THREADS=str(threads))
        for binary in bins.values():
            p = subprocess.run([binary, *cmd], capture_output=True, env={**env, "TY_LOG": "ty_python_semantic::types=debug"})
            paths = re.findall(r"Checking file '([^\n]+)'", p.stderr.decode())
            assert sorted(str(Path(x).relative_to(Path.cwd())) for x in paths) == spec["files"]
            assert p.returncode == spec["validation"]["status"]
            if expected is None:
                expected = p.stdout
            assert p.stdout == expected
    with tempfile.TemporaryDirectory(dir=directory) as temp:
        linked = Path(temp) / "ty"
        cg = Path(temp) / "cachegrind.out"
        for arm in "ABBA":
            p = subprocess.run([
                "valgrind", "--tool=cachegrind", "--fair-sched=yes",
                f"--cachegrind-out-file={cg}", f"--log-file={temp}/vg.log", bins[arm], *cmd,
            ], env=env, capture_output=True)
            assert p.returncode == spec["validation"]["status"] and p.stdout == expected and not p.stderr
            instructions = int(cg.read_text().splitlines()[-1].split()[1])
            print("instructions", arm, instructions, file=sys.stderr)
        writer = csv.writer(sys.stdout)
        with (here / "pairs.csv").open() as file:
            writer.writerow(next(csv.reader(file)))
        for batch, counts in enumerate(((1, 4), (4, 1)), 1):
            for threads in counts:
                env.update(TY_MAX_PARALLELISM=str(threads), RAYON_NUM_THREADS=str(threads))
                for pair in range(spec["pairs"] + 1):
                    order = "AB" if not pair or (pair + batch) % 2 == 0 else "BA"
                    row = {}
                    for arm in order:
                        linked.unlink(missing_ok=True)
                        os.link(bins[arm], linked)
                        with tempfile.TemporaryFile() as file:
                            start = time.perf_counter_ns()
                            proc = subprocess.Popen([linked, *cmd], env=env, stdout=file, stderr=subprocess.STDOUT)
                            _, status, usage = os.wait4(proc.pid, 0)
                            elapsed = time.perf_counter_ns() - start
                            proc.returncode = os.waitstatus_to_exitcode(status)
                            file.seek(0)
                            assert proc.returncode == spec["validation"]["status"] and file.read() == expected
                        row[arm] = [elapsed / 1e6, usage.ru_maxrss, 1000 * (usage.ru_utime + usage.ru_stime),
                                    usage.ru_nvcsw, usage.ru_nivcsw]
                    writer.writerow([version, batch, threads, pair, order, *row["A"], *row["B"]])


if __name__ == "__main__":
    if len(sys.argv) == 1:
        check_saved()
    else:
        replay(sys.argv[1], Path(sys.argv[2]))
