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

A class can inherit from both `B` and `C` without inheriting from `A`. Its instances satisfy both
clauses, so the union must include `B & C`.

```py
class A: ...
class B: ...
class C: ...

def check_overlap(x: object):
    if (isinstance(x, A) or isinstance(x, B)) and (isinstance(x, A) or isinstance(x, C)):
        reveal_type(x)  # revealed: A | (B & C)
    else:
        reveal_type(x)  # revealed: (~A & ~B) | (~A & ~C)
```

A repeated `isinstance` check should preserve the element type of a sequence.

```py
from collections.abc import Sequence

def check_generic(x: Sequence[int] | None):
    if (isinstance(x, list) or x is None) and (isinstance(x, list) or isinstance(x, tuple)):
        reveal_type(x)  # revealed: list[int]
```

The first two alternatives both narrow `x` to `list[Unknown] & Sequence[int]`. Only the first has
already applied the exact `isinstance(x, list)` check. On the second path, that check can use the
element type from `Sequence[int]`. The tuple alternative keeps the final checks necessary.

```py
from typing_extensions import TypeIs

def is_int_seq(x: object) -> TypeIs[Sequence[int]]:
    raise NotImplementedError

def check_repeated_filter(x: object):
    if ((isinstance(x, list) and is_int_seq(x)) or (isinstance(x, (list, bool)) and is_int_seq(x)) or isinstance(x, tuple)) and (
        isinstance(x, list) or isinstance(x, bytes)
    ):
        reveal_type(x)  # revealed: (list[Unknown] & Sequence[int]) | list[int & Unknown]
```

The same distinction matters when the filter is shared through an alias. Applying `shared` after
`first` adds nothing to the union. After `second`, the list check can still infer the element type.

```py
def check_shared_filter(x: object, skip_filter: bool):
    first = isinstance(x, list) and is_int_seq(x)
    second = isinstance(x, (list, bool)) and is_int_seq(x)
    shared = isinstance(x, list) or x is not None
    if (first and skip_filter) or (first and shared) or (second and shared):
        reveal_type(x)  # revealed: (list[Unknown] & Sequence[int]) | list[int & Unknown]
```

`None` comes first in the union because it satisfies both `x != "b"` and the first alternative of
the second clause.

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

Each use of an alias applies its own remaining checks. Here the first use keeps only `"a"` from the
`str` replacement. The second keeps `"b"` and also allows `None` from the original type.

```py
def check_shared_replacement(x: object):
    text_or_none = is_str(x) or x is None
    if (text_or_none and x == "a") or (text_or_none and (x == "b" or x is None)):
        reveal_type(x)  # revealed: Literal["a", "b"] | None
```

## Repeated alternatives and union order

The first condition repeats the same conjunction, so it contributes only once. In the second
condition the last alternative has an additional operation. Even though it narrows to the same type
as the first, it contributes separately. This matters because union simplification currently depends
on the order and multiplicity of gradual types.

```py
from typing import Any, Sequence
from typing_extensions import TypeIs

def is_sequence(x: object) -> TypeIs[Sequence[Any]]:
    raise NotImplementedError

def accepts_anything(x: object) -> TypeIs[object]:
    return True

def check(x: Any):
    if not is_sequence(x) or x != "a" or not is_sequence(x):
        reveal_type(x)  # revealed: Any & ~Literal["a"]
    if not is_sequence(x) or x != "a" or (not is_sequence(x) and accepts_anything(x)):
        reveal_type(x)  # revealed: Any
```

Grouping also matters for replacements. In the first condition, the inner `and` has already combined
the two replacements before the outer `and` adds another path through `outside_sequence`. In the
second, the final `and` combines all three paths together and removes the duplicate.

```py
from typing import Literal, TypeGuard
from ty_extensions import Intersection, Not

def outside_sequence(x: object) -> TypeGuard[Intersection[Any, Not[Sequence[object]]]]:
    raise NotImplementedError

def outside_a(x: object) -> TypeGuard[Intersection[Any, Not[Literal["a"]]]]:
    raise NotImplementedError

def check_grouping(x: Any):
    if outside_sequence(x) and ((outside_sequence(x) or outside_a(x) or accepts_anything(x)) and accepts_anything(x)):
        reveal_type(x)  # revealed: Any
    if (outside_sequence(x) and (outside_sequence(x) or outside_a(x) or accepts_anything(x))) and accepts_anything(x):
        reveal_type(x)  # revealed: Any & ~Literal["a"]
```

When the replacements come from a shared alias, the enclosing condition still determines which
duplicates to remove. The first condition forms one product and the second forms two.

```py
def check_shared_grouping(x: Any):
    guards = outside_sequence(x) or outside_a(x)
    if (guards or guards) and accepts_anything(x):
        reveal_type(x)  # revealed: Any & ~Literal["a"]
    if (guards and accepts_anything(x)) or (guards and accepts_anything(x)):
        reveal_type(x)  # revealed: Any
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
