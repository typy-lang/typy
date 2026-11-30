# ADR-0140: Fit a positional-only overload parameter by its place

## Status

Accepted

## Date

2026-11-26

## Context

ADR-0112 fits each overload parameter to the implementation's parameter
of the same name, passed alike. Typeshed writes functions whose result
type depends on how many values a call passes with one overload per
number of values, each value positional-only, and an implementation that
takes them with `*args`:

<!-- typy-expect: accepted -->
```python
from typing import overload


@overload
def total(a: int, /) -> int: ...
@overload
def total(a: str, b: str, /) -> str: ...
def total(*values: int | str) -> int | str:
    if isinstance(values[0], str):
        return "".join(str(value) for value in values)
    return sum(value for value in values if isinstance(value, int))


print(total(1) + 1, total("a", "b").upper())
```

`itertools.product`, `zip_longest` and `map` are written so. A call
passes a positional-only value by its place, never by its name, so the
names of the overload and the implementation need not agree.

## Options considered

1. **Keep fitting by name.** Every function typeshed types per number of
   values stays out of reach.
2. **Fit a positional-only parameter by its place.** It is taken by the
   implementation's positional parameter in that place, whatever its
   name, or by `*args`, which then takes each later positional value too.

## Decision

Option 2, as the typing specification describes it. A value `*args` takes
is checked against the type of one item of `*args`. An overload whose
positional-only value a call may leave out, and which `*args` would take,
is E0432, since `*args` has no default to stand in for it. In the body's
check against an overload, and in a copy made for an overload's calls
(ADR-0138), `*args` holds values of the types the overload gives it.

## Consequences

- An overload set typed per number of values, as typeshed writes it, is
  accepted, and a call binds its values into `*args`.
- An implementation whose parameter takes a value by position or by name
  fits an overload that takes it by position only.

## Related requirements

TYP-29, TYP-35, LIB-35, ADR-0112, ADR-0138.
