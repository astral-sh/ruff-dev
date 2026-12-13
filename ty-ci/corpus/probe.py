from itertools import product
print('from typing import overload, Any, Self, Callable, reveal_type\nfrom functools import partial')
for i,(r,a,b) in enumerate(product(['Self','int','list[T]'], ['T','list[T]','tuple[T,T]','Callable[[T], T]'],['object','complex'])):
 print(f"""
class C{i}:
    @overload
    def __new__[T: (str, bytes)](cls, x: {a}, *, y: T | None=None) -> {r}: ...
    @overload
    def __new__(cls, x: {b}, *, y: object=None) -> bytes: ...
    def __new__(cls, x, *, y=None) -> Any: ...
def probe{i}(v: Any, s:str, u: str | complex):""")
 for x in ['1j','[1j]','(1j,1j)','v','s','u','lambda x: 1j']:
  for y in ['',' , y=1j']:
   print(f"    reveal_type(C{i}({x}{y}))\n    reveal_type(partial(C{i}, {x}{y})())")
