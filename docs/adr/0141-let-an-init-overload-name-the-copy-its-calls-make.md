# ADR-0141: Let an `__init__` overload name the copy its calls make

## Status

Accepted

## Date

2026-11-26

## Context

A call of a generic class makes the copy whose type arguments the
arguments of `__init__` give (GEN-01, ADR-0028). Some classes make a copy
that no parameter's type names. `itertools.count()` makes a `count[int]`
without any argument, and `itertools.product(a, b)` makes a
`product[tuple[A, B]]` from two iterables. Typeshed writes these with
overloads of `__new__` that return the copy. Before 0.13 a call of a
class was also checked against the implementation of `__init__` alone,
so it ignored the overloads.

## Options considered

1. **Overloads of `__new__`, as typeshed writes them.** TyPy makes an
   instance and runs `__init__` on it, and has no `__new__` that returns
   another object; adding one changes how every class is made.
2. **Overloads of `__init__` whose `self` names the copy.** mypy and
   pyright read `def __init__(self: "count[int]") -> None` this way, and
   CPython runs it, since the annotation is only a string.
3. **Solve the copy from the implementation.** `count()` has no argument
   to give `N`, so the call stays E0404.

## Decision

Option 2. A call of a class takes the first overload of its `__init__`
that takes the arguments, as a call of any overloaded method does. The
copy it makes is the one the overload's `self` names, with the overload's
own type parameters solved from the arguments, or, for an overload whose
`self` is the class, the one whose type arguments the overload's
parameter types give. The implementation of `__init__` runs, as for any
overload. Only an overload of `__init__` may name a copy of its class
with `self`; in another method an annotated `self` is still the class or
E0404.

## Consequences

- `itertools` is written as CPython's classes and typed as typeshed
  types them (LIB-35).
- A call of a class that no overload of its `__init__` takes is E0432,
  where the implementation took it before.

## Related requirements

TYP-35, TYP-29, GEN-01, LIB-35, ADR-0028, ADR-0112, ADR-0137.
