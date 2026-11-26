# ADR-0142: Convert an `Any` value to a type parameter in each copy

## Status

Accepted

## Date

2026-11-26

## Context

An `Any` value converts where another type is declared, through a test of
its class or a function TyPy writes for the type (ADR-0125, ADR-0129).
A generic function's body is checked once with its type parameters
opaque, and each copy is checked again with its types and compiled
(ADR-0023). In that first check a type parameter is no type a test
decides, so an `Any` value where one is declared was E0402 or E0405:

<!-- typy-expect: accepted -->
```python
from typing import Any


def first[T](rows: list[Any], like: T) -> T:
    return rows[0]


print(first([3], 0) + 1, first(["a"], "").upper())
```

`itertools.product` and `zip_longest` build each result from values of
the iterables they were given, of any types, and return it where their
copy's type parameter is declared, `tuple[int, str]` for one copy.

## Options considered

1. **Keep refusing.** A generic class that holds values of many types
   needs a cast that names the type parameter, which a test cannot check
   either.
2. **Let the value through in the generic body, and convert it in each
   copy.** The body that is checked once is never compiled; each copy
   reads the value against its own type, where the conversions of
   ADR-0125 and ADR-0129 apply, with their `TypeError` for a value of
   another type.

## Decision

Option 2. Where the declared type names a type parameter, an `Any` value
has that type in the generic body. Each copy converts it as an `Any` value
converts where the copy's type is declared, and a copy whose type no `Any`
value converts to reports the error there, as GEN-18 leaves comparisons
to the copies.

For the same reason an implementation's `*args` of `object` or `Any`
values keeps its type when the body is checked against each overload and
in a copy made for an overload's calls, where ADR-0140 gives `*args` the
overload's types: the body reads those values as objects.

## Consequences

- A generic class may keep its values as `Any` and return them where its
  type parameter is declared, as `itertools` does (LIB-35).
- A value of another type raises `TypeError` in the copy that reads it,
  as anywhere an `Any` value converts.

## Related requirements

TYP-25, GEN-03, GEN-18, LIB-35, ADR-0023, ADR-0125, ADR-0129.
