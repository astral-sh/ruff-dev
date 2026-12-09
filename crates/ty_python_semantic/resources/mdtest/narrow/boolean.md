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

## Fallthrough after independent compound tests

After each failed pair of attribute checks, either attribute could be missing. Once at least 32
intersections would split again, ty keeps those alternatives as they were before the test. A
successful test still narrows the subject, and later guards can still replace its type.

```py
from typing_extensions import TypeGuard, assert_type
from ty_extensions._internal import TypeOf

class Base:
    value: int

class Wrapped(Base): ...

def single_check(x: object):
    if not isinstance(x, Wrapped) and isinstance(x, Base):
        return
    reveal_type(x)  # revealed: Wrapped | ~Base

def is_int(x: object) -> TypeGuard[int]:
    return isinstance(x, int)

def dispatch(x: object):
    if hasattr(x, "a0") and hasattr(x, "b0"):
        return
    if hasattr(x, "a1") and hasattr(x, "b1"):
        return
    if hasattr(x, "a2") and hasattr(x, "b2"):
        return
    if hasattr(x, "a3") and hasattr(x, "b3"):
        return
    if hasattr(x, "a4") and hasattr(x, "b4"):
        return

    before = x
    if hasattr(x, "a5") and hasattr(x, "b5"):
        reveal_type(x.a5)  # revealed: object
        return
    assert_type(x, TypeOf[before])

    if not isinstance(x, Wrapped) and isinstance(x, Base):
        reveal_type(x.value)  # revealed: int
        return
    assert_type(x, TypeOf[before])

    if is_int(x):
        reveal_type(x)  # revealed: int
```

The limit leaves unambiguous alternatives alone. Here `Known` always matches the last test and
cannot reach the final return.

```py
from typing import final

class Open: ...

@final
class Known:
    left: int
    right: int

def remaining(x: Open | Known) -> Open | None:
    if hasattr(x, "a0") and hasattr(x, "b0"):
        return None
    if hasattr(x, "a1") and hasattr(x, "b1"):
        return None
    if hasattr(x, "a2") and hasattr(x, "b2"):
        return None
    if hasattr(x, "a3") and hasattr(x, "b3"):
        return None
    if hasattr(x, "a4") and hasattr(x, "b4"):
        return None
    if hasattr(x, "left") and hasattr(x, "right"):
        return None
    return x
```
