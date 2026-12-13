"""Independent instruction feedback for the regression controls. Excluded from wall scores."""
import hashlib, os, json, pathlib, tempfile, subprocess, re, sys
d = pathlib.Path(__file__).resolve().parent
vg = os.environ.get("VG","valgrind")
env = dict(os.environ, RAYON_NUM_THREADS="1", TY_MAX_PARALLELISM="1")
def count(cmd,cwd):
    with tempfile.NamedTemporaryFile() as fh:
        p = subprocess.run([vg,"--tool=cachegrind","--cache-sim=no","--branch-sim=no",
           "--cachegrind-out-file=/dev/null","--log-file="+fh.name,*cmd],cwd=cwd,env=env,capture_output=True)
        t=fh.read().decode()
        ref = re.search(r'I\s+refs:\s*([0-9,]+)',t)
        if not ref:
            raise ValueError((t, p.stderr))
        return [int(ref.group(1).replace(",","")), p.returncode,
                hashlib.sha256(p.stdout).hexdigest(), hashlib.sha256(p.stderr).hexdigest()]
with tempfile.TemporaryDirectory() as tmp:
    p = pathlib.Path(tmp)
    for n in (1000000, 2000000):
        (p/"loop.s").write_text(f""".globl _start
_start:
mov ${n},%ecx
again: dec %ecx
jnz again
xor %edi,%edi
mov $60,%eax
syscall
""")
        subprocess.run(["gcc","-nostdlib","-static","-o","loop","loop.s"],cwd=p,check=True)
        assert count([p/"loop"],p)[:2] == [2*n+4,0]
print(json.dumps({"counter":subprocess.check_output([vg,"--version"]).decode().strip(),"loops":[2000004,4000004]}),flush=True)
refs = {r["name"]:r["rows"][0][0][3:] for r in map(json.loads,(d/"repeat1b1").open())}
for j in map(json.loads,(d/"freeze").open()):
    name=j["name"]
    if name not in refs: continue
    for b in [1,2]:
        order = ["base","v6bin"][::1 if b==1 else -1]
        data={k:count([d.parent/k,*j["cmd"]],pathlib.Path("/workspace/proj")/name) for k in order}
        assert all(r[1:]==refs[name] for r in data.values())
        print(json.dumps({"project":name,"batch":b,"counts":data}),flush=True)
