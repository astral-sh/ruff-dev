# Narrowing in boolean expressions

In `or` expressions, the right-hand side is evaluated only if the left-hand side is **falsy**. So
when the right-hand side is evaluated, we know the left side has failed.

Similarly, in `and` expressions, the right-hand side is evaluated only if the left-hand side is
**truthy**. So when the right-hand side is evaluated, we know the left side has succeeded.

## Narrowing in `or`

```py
class A: ...

def _(x: A | None):
    isinstance(x, A) or reveal_type(x)  # revealed: None
    x is None or reveal_type(x)  # revealed: A
    reveal_type(x)  # revealed: A | None
```

## Narrowing in `and`

```py
from typing import final

class A: ...

def _(x: A | None):
    isinstance(x, A) and reveal_type(x)  # revealed: A
    x is None and reveal_type(x)  # revealed: None
    reveal_type(x)  # revealed: A | None

@final
class FinalClass: ...

# We know that no subclass of `FinalClass` can exist,
# therefore no subtype of `FinalClass` can define `__bool__`
# or `__len__`, therefore `FinalClass` can safely be considered
# always-truthy, therefore this always resolves to `None`
reveal_type(FinalClass() and None)  # revealed: None
```

## Multiple `and` arms

```py
class A: ...

def _(x: A | None, flag1: bool, flag2: bool):
    flag1 and isinstance(x, A) and reveal_type(x)  # revealed: A
    isinstance(x, A) and flag1 and reveal_type(x)  # revealed: A
    reveal_type(x) and isinstance(x, A) and flag2  # revealed: A | None
```

## Multiple `or` arms

```py
class A: ...

def _(x: A | None, flag1: bool, flag2: bool, flag3: bool):
    flag1 or isinstance(x, A) or reveal_type(x)  # revealed: None
    isinstance(x, A) or flag2 or reveal_type(x)  # revealed: None
    reveal_type(x) or isinstance(x, A) or flag3  # revealed: A | None
```

## Multiple predicates

```py
from typing import Literal

class A: ...

def _(x: A | None | Literal[1]):
    x is None or isinstance(x, A) or reveal_type(x)  # revealed: Literal[1]
```

## Mix of `and` and `or`

```py
from typing import Literal

class A: ...

def _(x: A | None | Literal[1]):
    isinstance(x, A) or x is not None and reveal_type(x)  # revealed: Literal[1]
```

## Narrowing after a nested boolean expression

A later operand sees the narrowing from earlier operands. After the expression, only the narrowing
that preceded it still applies.

```py
def check(value: int | str | None, flag: bool):
    if value is None:
        return

    isinstance(value, str) and (flag or reveal_type(value))  # revealed: str
    reveal_type(value)  # revealed: int | str
```

## Rechecking attributes after failed pairs

Each early return rules out values with both attributes in the pair. The first pair makes the nested
`hasattr` checks contradictory. The last pair rules out `int`, since integers have both `real` and
`imag`.

```py
def check(value: object):
    if hasattr(value, "x") and hasattr(value, "y"):
        return
    reveal_type(value)  # revealed: ~<Protocol with members 'x'> | ~<Protocol with members 'y'>
    if hasattr(value, "width") and hasattr(value, "height"):
        return
    if hasattr(value, "real") and hasattr(value, "imag"):
        return

    if hasattr(value, "y"):
        if hasattr(value, "x"):
            reveal_type(value)  # revealed: Never
    if isinstance(value, (int, str)):
        reveal_type(value + "!")  # revealed: str
```

## Generic operands after failed attribute checks

`None` already belongs to the narrowed type of `value`, so the conditional expression preserves that
type. Both operands have the same specialization of `Box`, so only forward operator methods apply.

```toml
[environment]
python-version = "3.12"
```

```py
class Box[T]:
    def __init__(self, item: T): ...
    def __add__(self, other: object) -> int:
        return 1

    def __radd__(self, other: object) -> str:
        return ""

    def __rsub__(self, other: object) -> str:
        return ""

def check(value: object, flag: bool) -> int | None:
    if hasattr(value, "x") and hasattr(value, "y"):
        return None
    if hasattr(value, "width") and hasattr(value, "height"):
        return None

    maybe_value = value if flag else None
    left = Box((value,))
    right = Box((maybe_value,))
    left - right  # error: [unsupported-operator]
    return left + right  # ok
```

## Conditional `object.__getattr__` in a custom typeshed

Inferring `result` also determines whether `object` supplies arbitrary attributes through
`__getattr__`. The union retains the `False` arm, which provides `marker` in these stubs.

```toml
[environment]
typeshed = "/typeshed"
```

`/typeshed/stdlib/builtins.pyi`:

```pyi
class object:
    if result is False:
        def __getattr__(self, name: str) -> object: ...

class type: ...
class str: ...

class bool:
    marker: str

def hasattr(obj: object, name: str, /) -> bool: ...

subject: object
result = False if hasattr(subject, "a") and hasattr(subject, "b") else subject
```

```py
from builtins import result

result.marker  # error: [missing-union-attribute]
```

## Metaclass supplying `__getattr__` in a custom typeshed

The metaclass initializer assigns `__getattr__` to the classes it initializes. Its reachability
depends on `result`, whose attribute checks consult the getter. Inferring the imported value should
reach a fixed point.

```toml
[environment]
typeshed = "/typeshed"
```

`/typeshed/stdlib/builtins.pyi`:

```pyi
class object: ...

class type:
    if result is False:
        def __init__(cls) -> None:
            cls.__getattr__ = lambda self, name: None

class str: ...
class bool: ...

def hasattr(obj: object, name: str, /) -> bool: ...

subject: object
if (hasattr(subject, "a") and hasattr(subject, "b")) or hasattr(subject, "c"):
    result = str()
else:
    result = subject
```

```py
from builtins import result
```
