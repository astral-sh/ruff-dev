from itertools import product
print('''from typing import Any, reveal_type, overload, Literal, Callable, TypedDict
from functools import partial

class K(TypedDict):
    z: str
''')
for i,(x,y,z,e) in enumerate(product(['T','complex','Callable[[T], str]'], ['T','list[T]','U'], ['U','str','list[U]'], ['object','str'])):
 print(f'''
@overload
def f{i}[T: (str, int), U](x: {x}, y: {y}, *, z: {z}) -> tuple[T, U]: ...
@overload
def f{i}(x: {e}, y: {e}, *, z: {e}) -> bytes: ...
def f{i}(x,y,*,z): ...
def check{i}(v: Any, s: str, u: str | complex, k:K, kw:dict[str,Any], pair:tuple[str,int], many:tuple[int,...]):
''')
 for a in ['1j, [1j]','s, u','u, v','v, s','lambda b:b, v','*pair','*many']:
  for b in ['z=v','z=[1j]','**k','**kw']:
   print(f'    reveal_type(f{i}({a}, {b}))\n    reveal_type(partial(f{i}, {a})({b}))')
