import subprocess,os,tempfile,hashlib
from pathlib import Path
root=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as tmp:
 p=Path(tmp)
 # Without any compound statements, deletion and conditional rebinding can
 # use all the available nodes in the reachability arena.
 (p/"saturation.py").write_text(
     'p: bool = bool(input())\nd = {"0": 1}\n'
     + 'd = {"a": 1}\np and (d:=2)\ndel d\np and (d:=1) or (p and (x:=2))\n'*281
     + 'y = 1\np is None and (y := 2)\nreveal_type(y)\n')
 (p/"data.py").write_text('"""Data."""\nfrom builtins import str\nexport = {"key": {"nested": str(0)}}\n')
 for i in (50,51,52,54,55,56,63,65):
  source = """def f(p: bool, r: range):
    x = 1
    for _ in r:
        reveal_type(x)
        if p:
            x = 2
"""
  source+=''.join(f'    if p:\n        d = {{"{j}": 1}}\n' for j in range(i))
  (p/f"loop_{i}.py").write_text(source)
 (p/"tables.py").write_text('''plain = {"key": {"nested": 1}, "other": {"ignored": 3}}
reveal_type(plain)
reveal_type(plain.get("key"))
reveal_type(plain.keys())
reveal_type(plain.copy())
reveal_type(plain.values())
reveal_type(plain.items())
other = {"k": 1}
alias = other
alias.update({"m": 2})
reveal_type(other)
''')
 (p/"consumer.py").write_text('''from tables import plain, other
from data import export
reveal_type(export["key"])
reveal_type(plain["key"])
reveal_type(other["k"])
def fun(k: int): pass
fun(**other)
''')
 (p/"branch.py").write_text('''data = {"x": 1}
z = (data := {"r": 2}) if bool() else {"m": "test"}
reveal_type(data)
compressed = {(data := {"y": 3}).get("y") for item in range(10)}
reveal_type(data)
reveal_type(compressed)
''')
 (p/"pattern.py").write_text('''data = {"x": 1}
match data:
    case {"x": value}: reveal_type(value)
''')
 for t in '14':
  result=[]
  for b in ['off','guard112']:
   r=subprocess.run([root/b,'check','--python-version','3.12'],env=dict(os.environ,TY_MAX_PARALLELISM=t,RAYON_NUM_THREADS=t),cwd=tmp,capture_output=True)
   result.append((r.returncode,r.stdout,r.stderr))
   assert b'Literal[1] | Unknown' in r.stdout and b'Literal[1, 2]' in r.stdout
   print(t,b,r.returncode,hashlib.sha256(r.stdout).hexdigest(),hashlib.sha256(r.stderr).hexdigest())
  assert result[0]==result[1]
