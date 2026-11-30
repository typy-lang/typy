# ADR-0125: Bind an operation on `Any` by a test of the value's type at each site

## Status

Accepted

## Date

2026-11-24

## Context

ADR-0094 decided that the operations of a `typing.Any` value bind when the
program runs, with CPython's errors, and that only code that uses `Any`
pays (TYP-25, OI-35). It chose the mechanism too: each class reachable by
an `Any` value emits a table of its attributes and methods, with an
adapter for each that boxes and unboxes the arguments, and each site
caches the binding it found last.

That mechanism writes the meaning of every operation a second time: once
in the checker and lowering for typed code, and again in the adapters and
in a runtime dispatcher for each method of the built-in types. The checker
already checks one operation once for each member of a union
(`each_member`, ADR-0027) and tests the member when the program runs.

## Options considered

1. **Name tables and a cache at each site** (ADR-0094). One lookup for an
   operation and small sites, but an adapter for every method of every
   class an `Any` value may reach, a runtime dispatcher for the built-in
   methods, and two places that state what each operation means.
2. **A test of the value's type at each site.** The checker checks the
   operation once for each type that supports it, with the value read as
   that type, and lowering tests the value's type and runs the arm of the
   type it finds.

## Decision

Option 2, chosen by the project on 2026-11-24. It supersedes ADR-0094's
name tables and cache; the rest of ADR-0094 stands and is restated here.

- An `Any` value is held as an `object` (ADR-0090). Any value converts to
  `Any` as it converts to `object`.
- An `Any` value converts to a declared type through the check of a cast
  (ADR-0091), which raises `TypeError` when the value is not of the type.
- The operations every object has, such as `str`, `repr`, `==`, `is`,
  `hash`, a truth test and `isinstance`, work on an `Any` value as on an
  `object`, and `isinstance` narrows it.
- Any other operation on an `Any` value, such as an attribute, a method, an
  operator, an item or a call, is checked once for each candidate type: the
  built-in scalar types, and each class of the program that has the name
  the operation uses. A candidate whose check fails is dropped. Lowering
  tests the value's type against each remaining candidate in turn, runs
  that arm as typed code and converts its result to `Any`; when no arm
  matches, it raises the `TypeError` or `AttributeError` CPython raises,
  with its text and the name of the value's type.
- The built-in collections are read and written through runtime functions
  that follow the item kind each collection records (ADR-0126).

## Consequences

- Each type behaves through `Any` as it does in typed code, since one
  checker and one lowering give both.
- Code that does not use `Any` is unchanged. A site that uses `Any` grows
  by one test and one arm for each candidate type; the arms are the code a
  typed program would have.
- No class emits a name table, and the runtime holds no cache.
- The checker no longer proves operations on `Any` values; their errors
  come when the program runs, as in CPython.

## Related requirements

TYP-25, TYP-10, TYP-14, TYP-23, TYP-24, NFR-07, OI-35, ADR-0027, ADR-0090,
ADR-0091, ADR-0094, ADR-0126.
