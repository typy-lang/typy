# ADR-0137: Resolve every form of overload at the call

## Status

Accepted

## Date

2026-11-26

## Context

ADR-0112 checks a call of a function with `@overload` signatures against
the first overload that takes it, runs the implementation, and reads its
result as that overload's. 0.12 accepted that form for functions and
methods and refused the others with E0201: static, class and special
methods, overloads inside functions and blocks, decorated and generic
implementations, overloads in generic and protocol classes, a method a
derived class overrides, and calls that unpack with `*` or `**`. TYP-35
asks for all of them, and typeshed writes `bisect` and `heapq` with
generic overloads for `key` (LIB-27).

## Options considered

1. **Resolve each form at the call, through what the form already
   compiles to.** The overloads travel with the function: to a copy of a
   generic class's method, to a protocol's dispatcher, to the bridge a
   class method gets, and to a nested function. A call picks the overload
   as ADR-0112 does wherever the function is called.
2. **Dispatch when the program runs.** Test the arguments' types against
   each overload and call one body per overload, as
   `functools.singledispatch` does. CPython runs only the implementation
   for `@overload`, so the bodies would differ from CPython's.
3. **Keep refusing the forms.** Programs typed for mypy and the typeshed
   signatures of `bisect` and `heapq` stay out of reach.

## Decision

Option 1. Each form takes the overload a call picks to what it calls:

- `@staticmethod` and `@classmethod` stay on an overload, and any other
  decorator on one is E0404, since CPython ignores the decorators of an
  `@overload` definition and a different one would mislead the reader.
- A special method's overloads give an operator's result, an operand of
  each overload being the value the operator passes.
- Overloads inside a function or a block are kept by the implementation
  that follows them, and a decorated implementation is called through the
  value its decorators return, its result read as the overload's.
- An overload with type parameters of its own is solved from the
  arguments, and a generic implementation runs as a copy for the types
  the overload gives (ADR-0138).
- A copy of a generic class, a protocol's dispatcher and an override take
  the overloads of the method they copy, dispatch or override, so a call
  through the base or the protocol reads the overload its signature
  names.
- A call that unpacks with `*` or `**` goes through an adapter of the
  overload it fits, which takes the overload's parameter types and calls
  the implementation, so unpacking binds as for any function (EXP-17).

## Consequences

- Programs with these forms compile and print what CPython prints.
- `bisect` and `heapq` take `key` as typeshed writes it.
- A call of an overloaded function costs what a call of its
  implementation costs, plus the checked cast of its result where the
  overload's result is narrower than the implementation's.

## Related requirements

TYP-35, TYP-29, LIB-27, EXP-17, ADR-0112, ADR-0138.
