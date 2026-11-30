# ADR-0138: Run a generic implementation as a copy for each overload

## Status

Accepted

## Date

2026-11-26

## Context

A generic function compiles to one copy per set of type arguments
(GEN-03). An overloaded function with a generic implementation, such as
the `key` overloads of `heapq.nlargest`, runs as a copy too:

<!-- typy-expect: accepted -->
```python
from collections.abc import Callable
from typing import overload


@overload
def largest[T](items: list[T], key: None = None) -> T: ...
@overload
def largest[T, K](items: list[T], key: Callable[[T], K]) -> T: ...
def largest[T, K](items: list[T], key: Callable[[T], K] | None = None) -> T:
    if key is None:
        return max(items)
    return max(items, key=key)


print(largest([3, 8]), largest(["bb", "a"], key=lambda word: len(word)))
```

A copy made from the types alone checks both branches. The copy for the
first call has no type for `K`, and the copy for the second compares the
items themselves, which need not have an order. Neither branch runs in
that copy, but each is an error there.

## Options considered

1. **One copy per set of types, `object` for a type parameter the overload
   leaves open.** The branch for the other overload is still checked, and
   an `object` has no order.
2. **`Any` for an open type parameter.** The branch that reads it is
   checked as it runs, but the copy for the `key` overload still compares
   items that have no order.
3. **A copy per overload, whose parameters have the overload's types.**
   In the copy for the first overload `key` is `None`, and in the copy for
   the second it is a `Callable`, so a test `key is None` is decided by the
   types, and the branch it rules out is neither checked nor compiled
   (ADR-0111).

## Decision

Option 3. A call that an overload takes runs the copy of the generic
implementation for the types the overload gives its type parameters,
`object` for one it gives none. When one of the overload's parameter types
is narrower than the implementation's, the copy takes the overload's
types and is kept apart from the plain copy of those types. A method keeps
the plain copy, since its class's slot holds it.

A test `x is None` is decided by the type of `x` throughout a program: a
value of type `None` always is `None`, and a value of a type that does not
hold `None` never is. A value's static type holds for every value when the
program runs, as ADR-0111 reasons for `isinstance`. A type that names a
type parameter is decided in each copy instead.

A call in the body of a generic function, which no copy compiles, is
checked with the types it gives, and each copy checks it again with its
own.

## Consequences

- `bisect`, `insort`, `merge`, `nlargest` and `nsmallest` take `key`
  without boxing the items or comparing them.
- An overloaded generic function may compile to one more copy per
  overload whose types are narrower than the implementation's.
- A branch under `if x is None:` with `x: int` is no longer checked or
  compiled, as mypy leaves it unchecked by default.

## Related requirements

TYP-35, TYP-34, GEN-03, LIB-27, ADR-0111, ADR-0137.
