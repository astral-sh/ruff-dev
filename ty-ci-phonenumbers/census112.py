import ast, pathlib
def count(node):
 if not isinstance(node,ast.Dict):return 0
 return sum(isinstance(key,ast.Constant) and isinstance(key.value,str) for key in node.keys)+sum(count(n) for n in node.values)
files=entries=0
for path in sorted(pathlib.Path("proj/phones/python/phonenumbers").rglob("*.py")):
 src=path.read_text()
 if '[' in src or '**' in src:continue
 body=ast.parse(src).body
 if not body or not isinstance(last := body[-1], ast.Assign):continue
 if len(last.targets)!=1 or not isinstance(last.targets[0],ast.Name):continue
 if not all(isinstance(n,(ast.Import,ast.ImportFrom))
            or isinstance(n,ast.Expr) and isinstance(n.value,ast.Constant)
            and isinstance(n.value.value,str) for n in body[:-1]):continue
 found=count(last.value)
 if found:
  print(found,path)
  files+=1;entries+=found
print(files,entries)
