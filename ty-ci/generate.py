import itertools
print('''from typing import Any, Literal, Callable, Protocol, reveal_type

class Sink[T](Protocol):
    def put(self, value: T) -> None: ...
class Box[T]:
    item: T
type Nest[T] = list[T] | dict[str, Nest[T]]
def accept[T,U](src: T | list[U], dst: Sink[T] | Box[U], transform: Callable[[U], T]) -> tuple[T, U]: raise NotImplementedError
def combine[T,U](x: Box[T], y: Box[U], other: T | U) -> tuple[T, U]: raise NotImplementedError
''')
tys=['int','str','Literal[1]','list[int]', 'Any','Nest[str]','V']
for i,(a,b,c) in enumerate(itertools.product(tys,repeat=3)):
 print(f"""def check{i}[V](value: {a}, target: Sink[{b}] | Box[{c}], fn: Callable[[{a}], {b}], x: Box[{a}], y: Box[{b}], other: {c}):
    reveal_type(accept(value,target,fn))
    reveal_type(combine(x,y,other))
""")
