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

## Repeated guards

If none of the clauses match, either the shared guard failed or all the comparisons failed.

```py
def check(x: str | None):
    if (x is not None and x == "a") or (x is not None and x == "b") or (x is not None and x == "c"):
        reveal_type(x)  # revealed: Literal["a", "b", "c"]
    else:
        reveal_type(x)  # revealed: None | (str & ~Literal["a"] & ~Literal["b"] & ~Literal["c"])
```

An earlier cross term can simplify to `None` before the two copies of the guard meet. Preserve the
order of the inferred union in that case.

```py
def check_order(x: str | None):
    if (x != "b" or x is None) and (x is None or x == "a"):
        reveal_type(x)  # revealed: None | Literal["a"]
```

A `TypeGuard` can replace the previous type. Its position still matters.

```py
from typing import TypeGuard

def is_str(x: object) -> TypeGuard[str]:
    return isinstance(x, str)

def check_replacement(x: int | None):
    if (x is None or is_str(x)) and (x is None or x == 1):
        reveal_type(x)  # revealed: None
    if (x is None or x == 1) and (x is None or is_str(x)):
        reveal_type(x)  # revealed: str | None
```

## A shared guard can overlap a more specific alternative

Even when both clauses allow `None`, a positive constraint can contribute another specialization of
the subject. Dropping that alternative would hide an invalid call to `append`.

```toml
[analysis]
strict-generic-narrowing = true
```

```py
from typing import Any, Literal, Protocol, TypeVar
from typing_extensions import TypeIs

T = TypeVar("T", bound=str)

class P(Protocol[T]):
    def __dir__(self) -> list[T]: ...

def is_names(x: object) -> TypeIs[P[Literal["name"]]]:
    raise NotImplementedError

def check(x: P[Any]):
    if (x is None or is_names(x)) and (x is None or x is True):
        if x is None:
            reveal_type(x)  # revealed: (P[Any] & None) | (P[Literal["name"]] & None)
            x.__dir__().append("bad")  # error: [invalid-argument-type]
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
