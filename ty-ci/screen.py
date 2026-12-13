"""Compare full checks and file sets. A single native pair per project is an unscored screen."""
import collections, hashlib, json, os, pathlib, re, statistics, subprocess, sys, tempfile, time
P = pathlib.Path
out = P(__file__).resolve().parent
threads = int(os.getenv("THREADS","4"))
n = int(sys.argv[1])
projects = set(sys.argv[2:])
debug = os.getenv("VERIFY","1") == "1"
priority = {"core","ray","transformers","tensorflow"}
frozen = sorted(map(json.loads,(out / "freeze").open()),key=lambda p:(p["name"] not in priority,p["name"]))
def digest(b):
    return hashlib.sha256(b).hexdigest()
def run(i, log=False):
    bin = out.parent / ("base","v6bin")[i]
    with tempfile.TemporaryFile() as a,tempfile.TemporaryFile() as b:
        start = time.perf_counter_ns()
        proc = subprocess.Popen([bin,*j["cmd"]],stdout=a,stderr=b,
                env=dict(env,TY_LOG="ty_python_semantic::types=debug") if log else env,cwd=cwd)
        _,s,r = os.wait4(proc.pid,0)
        dt = 1e-9*(time.perf_counter_ns()-start)
        rc = proc.returncode = os.waitstatus_to_exitcode(s)
        a.seek(0)
        b.seek(0)
        x, y = a.read(), b.read()
        sha = digest(x)
        outputs.setdefault(sha, x)
        if log:
            files = sorted(re.findall(rb"Checking file '([^\n]+)'",y))
            return [len(files), digest(b"\0".join(files)), rc, sha]
        return [dt,r.ru_maxrss,r.ru_utime+r.ru_stime,rc,sha,digest(y)]
for k,j in enumerate(frozen):
    name = j["name"]
    if name=="numpy" or projects and name not in projects:
        continue
    outputs = {}
    cwd = P("/workspace/proj",name)
    env = dict(os.environ, TY_MAX_PARALLELISM=str(threads), RAYON_NUM_THREADS=str(threads))
    def read(args):
        return subprocess.check_output(args,cwd=cwd,env=dict(env,UV_CACHE_DIR="/tmp/ovuv",UV_NO_CONFIG="1")).decode().strip()
    rev = read(["git","rev-parse","HEAD"])
    py = read([".venv/bin/python","-VV"])
    packages = read(["uv","pip","freeze","--python",".venv/bin/python"]).splitlines()
    if j["git"]!=rev or py!=j["python"] or sorted(packages)!=sorted(j["packages"]):
        print("freeze mismatch",name,rev,py,set(packages)^set(j["packages"]),file=sys.stderr)
        continue
    verify = [run(i, True) for i in (0,1)] if debug else None
    if n > 1:
        warm = [run(0), run(1)]
    rows = []
    for i in range(n):
        direction = -1 if (i+k)%2 else 1
        rows.append([run(arm) for arm in (0,1)[::direction]][::direction])
    first = rows[0][0]
    valid = all(x[3:]==first[3:]==y[3:] for x,y in rows)
    if debug:
        valid &= verify[0]==verify[1] and verify[0][0]>0 and verify[0][2:]==first[3:5]
    if n > 1:
        valid &= warm[0][3:]==warm[1][3:]==first[3:]
    if not valid:
        for h,bs in outputs.items():
            (out.parent/(name+"."+h[:16])).write_bytes(bs)
    print(json.dumps(dict(name=name,threads=threads,same=valid,verify=verify,rows=rows,
        ratio=statistics.median(y[0]/x[0] for x,y in rows))),flush=True)
