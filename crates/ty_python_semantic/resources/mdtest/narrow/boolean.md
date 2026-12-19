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

## Repeated guards

If all three clauses fail, `x` can be `None` or a string that differs from each tested literal.

```py
def check(x: str | None):
    first_pair = (x is not None and x == "a") or (x is not None and x == "b")
    if first_pair or (x is not None and x == "c"):
        reveal_type(x)  # revealed: Literal["a", "b", "c"]
    else:
        reveal_type(x)  # revealed: None | (str & ~Literal["a"] & ~Literal["b"] & ~Literal["c"])
        if x is not None:
            reveal_type(x)  # revealed: str & ~Literal["a"] & ~Literal["b"] & ~Literal["c"]

    if not (first_pair or x == "c"):
        reveal_type(x)  # revealed: None | (str & ~Literal["a"] & ~Literal["b"] & ~Literal["c"])
```

Since `False == 0`, failing the final comparison rules out both literals.

```py
def check_numbers(x: int | None):
    first_pair = (x is not None and x == 2) or (x is not None and x == 3)
    if not (first_pair or x == 0):
        reveal_type(x)  # revealed: None | (int & ~Literal[2] & ~Literal[3] & ~Literal[0] & ~Literal[False])
```

## Checking for None alongside an aliased predicate

`allowed` includes `None` in either ordering. After `present` excludes it, the separate `missing`
check adds it back.

```py
def check(x: str | None):
    missing = x is None
    allowed = (x is None or x != "a") and (x is None or x != "b")
    if missing or allowed:
        reveal_type(x)  # revealed: None | (str & ~Literal["a"] & ~Literal["b"])
    if allowed or missing:
        reveal_type(x)  # revealed: None | (str & ~Literal["a"] & ~Literal["b"])

    present = allowed and x is not None
    if present or missing:
        x.upper()  # error: [missing-union-attribute]
```

## Combining repeated checks with a type guard

A successful `is_text` call replaces the type of `x` with `str`. Checking `allowed` afterwards
excludes both literals from that branch. The order of the checks also determines which of `int` and
`None` appears first in the union.

```py
from typing import TypeGuard

def is_text(x: object) -> TypeGuard[str]:
    return isinstance(x, str)

def check(x: object):
    allowed = (x is None or x != "a") and (x is None or x != "b")
    supported = is_text(x) or isinstance(x, int) or x is None
    if allowed and supported:
        reveal_type(x)  # revealed: str | None | int
    if supported and allowed:
        reveal_type(x)  # revealed: (str & ~Literal["a"] & ~Literal["b"]) | int | None
    if supported and (allowed or is_text(x)):
        reveal_type(x)  # revealed: str | int | None
```

## Repeated guards on an unannotated parameter

When both clauses fail, we can exclude the tested literals from `Unknown`.

```py
def check(x):
    if (x is not None and x == "a") or (x is not None and x == "b"):
        return
    reveal_type(x)  # revealed: Unknown & ~Literal["a"] & ~Literal["b"]
```

## Repeated guards after excluding a literal

After the early return excludes `"b"`, `matches` can only be true for `"a"`.

```py
def check(x: str | None):
    matches = (x is not None and x == "a") or (x is not None and x == "b")
    if x == "b":
        return
    if matches:
        reveal_type(x)  # revealed: Literal["a"]
    else:
        reveal_type(x)  # revealed: None | (str & ~Literal["b"] & ~Literal["a"])
```

## Overlapping identity checks

Both `left` and `right` have type `list[Any]`. When `right` is `numbers`, the checks `x is numbers`
and `x is right` can both succeed, so the union also includes `list[int]`.

```py
from typing import Any

def check(x: object, left: list[Any], right: list[Any], numbers: list[int]):
    if (x is left or x is numbers) and (x is right or x is None):
        reveal_type(x)  # revealed: list[Any] | list[int]
        x.append("bad")  # error: [invalid-argument-type]
```
