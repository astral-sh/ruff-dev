"""Run from the workload directory. Supply two absolute binary paths, threads and pairs."""
import os, sys, subprocess, tempfile, re, time, hashlib, json, statistics
binaries = sys.argv[1:3]
threads, pairs = map(int, sys.argv[3:5])
cmd = ["check", "--python", ".venv", "numpy"]
env = dict(os.environ, TY_MAX_PARALLELISM=str(threads), RAYON_NUM_THREADS=str(threads))
def digest(data):
    return hashlib.sha256(data).hexdigest()

def run(i, debug=False):
    e = dict(env, TY_LOG="ty_python_semantic::types=debug") if debug else env
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start = time.perf_counter_ns()
        proc = subprocess.Popen([binaries[i], *cmd], env=e, stdout=out, stderr=err)
        _, status, ru = os.wait4(proc.pid, 0)
        dt = (time.perf_counter_ns() - start) * 1e-9
        rc = proc.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        err.seek(0)
        stdout, stderr = out.read(), err.read()
        if debug:
            files = sorted(re.findall(rb"Checking file '([^\n]+)'",stderr))
            return [len(files), digest(b"\0".join(files)), rc, digest(stdout)]
        return [dt, ru.ru_maxrss, rc, digest(stdout), digest(stderr)]
def record(*v):
    print(json.dumps(v), flush=True)
a, b = run(0), run(1)
record("warm", threads, a, b)
assert a[2:] == b[2:] and a[2] in [0, 1]
if not pairs:
    x, y = run(0, True), run(1, True)
    record("files", threads, x, y)
    assert x == y and x[0] > 0 and x[2:] == a[2:4]
else:
    base, new = [], []
    for i in range(pairs):
        if i % 2:
            y, x = run(1), run(0)
        else:
            x, y = run(0), run(1)
        assert x[2:] == y[2:] == a[2:]
        record("pair", i + 1, x[:2], y[:2])
        base.append(x)
        new.append(y)
    median = statistics.median
    ratios = [y[0] / x[0] for x, y in zip(base, new)]
    m = median(x[1] for x in base)
    n = median(y[1] for y in new)
    record("summary", dict(baseline_s=median(x[0] for x in base),
        candidate_s=median(x[0] for x in new), reduction=100*(1-median(ratios)),
        sd=statistics.pstdev(ratios), minimum=min(ratios), maximum=max(ratios),
        baseline_kib=m, candidate_kib=n, diff_kib=n-m, diff_pct=100*(n/m-1)))

