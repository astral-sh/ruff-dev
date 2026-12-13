import itertools
print('''from typing import Any, Literal, reveal_type

class Box[T]:
    item: T

def match[T,U](a: Box[T] | Box[U], b: Box[T] | Box[U], c: Box[T] | Box[U]) -> tuple[T,U]: raise NotImplementedError
''')
ts=['int', 'Literal[1]', 'Any', 'str', 'list[int]', 'V']
for i,(a,b,c) in enumerate(itertools.product(ts,repeat=3)):
 print(f"""def test{i}[V](a: Box[{a}], b: Box[{b}], c:Box[{c}]):
    reveal_type(match(a,b,c))
""")
