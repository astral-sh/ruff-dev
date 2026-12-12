"""Run from /workspace with an aa767877 build and the frozen Django environment."""
import hashlib, os, random, re, subprocess
root="/workspace/proj/django"
env=dict(os.environ,TY_MAX_PARALLELISM="1",RAYON_NUM_THREADS="1")
def check(paths,log=False):
    proc=subprocess.run(["/workspace/base","check","--python",".venv",*paths],cwd=root,
                        env=dict(env,TY_LOG="ty_python_semantic::types=debug") if log else env,
                        capture_output=True)
    assert proc.returncode==1
    if not log:
        assert not proc.stderr
    names=re.findall(rb"Checking file '([^\n]+)'",proc.stderr)
    return names,hashlib.sha256(proc.stdout).hexdigest()
files=sorted(check(["django"],True)[0])
assert len(files)==909
assert hashlib.sha256(b"\0".join(files)).hexdigest()=="4a9c1ad4fac68d2150e09dd7b37b6a53068d7fe250bbeb7c42a034f1d6ef917f"
paths=[name.decode().removeprefix(root+"/") for name in files]
random.Random(2).shuffle(paths)
q,w=(paths.index("django/db/models/sql/"+name+".py") for name in ("query","where"))
r,l=(paths.index("django/db/models/"+name+".py") for name in ("fields/related_lookups","lookups"))
print("Swapped arguments",q,w,r,l)
expected = [
    "1d34fb6825c74f8ee89f4a5f6b62b98ec9636b84a4b68df8cb7b72d141344c9a",
    "0adaf3dbaec5f4dac9a680d6d2c855f06a9b1e993d4369db4f794adee131468a",
    "79af53f963ed0581517d13e2cdf8ed940a353a90800f7aa7517e738b4a058988",
    "5452745f9a0e52f44ceae20821de2116c677852041f06a7f0a69a42173193b6e",
]
for mask, target in enumerate(expected):
    ps=paths.copy()
    if mask & 2:
        ps[q],ps[w]=ps[w],ps[q]
    if mask & 1:
        ps[r],ps[l]=ps[l],ps[r]
    order,h=check(ps,True)
    assert sorted(order)==files and h==target and check(ps)[1]==target
    if not mask:
        initial=order
    changes=[(i,f.decode()) for i,f in enumerate(order) if f!=initial[i]]
    assert len(changes)==2*mask.bit_count()
    print(mask,h,changes,flush=True)
