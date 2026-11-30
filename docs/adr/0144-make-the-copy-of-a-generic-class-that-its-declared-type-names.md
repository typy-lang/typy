# ADR-0144: Make the copy of a generic class that its declared type names

## Status

Accepted

## Date

2026-11-26

## Context

A call of a generic class makes the copy whose type arguments the
arguments of `__init__` give (GEN-01, ADR-0028), or the copy an overload
of `__init__` names (ADR-0141). Some calls give no type argument at all:

<!-- typy-expect: accepted -->
```python
from collections.abc import Callable


class Table[K, V]:
    def __init__(self, make: Callable[[], V]) -> None:
        self.make = make
        self.rows: dict[K, V] = {}


groups: Table[str, list[int]] = Table(list)
print(groups.rows)
```

No argument gives `K`, and `list` gives no item type, so the call was
E0404 although the declared type says which copy the program wants.
`defaultdict(list)`, the usual way to write a `defaultdict`, has this
shape. mypy and pyright solve such a call from its context: the declared
type first, then the arguments. A `frozendict(...)` call already took the
copy expected (DAT-18).

## Options considered

1. **Solve from the arguments, then fill the type parameters they leave
   open from the declared copy.** A call whose arguments give another
   type, such as `Pair(1.5, None)` where `Pair[float, str | None]` is
   declared, still makes `Pair[float, None]`, which the declared type
   then refuses, since a copy is invariant in its type arguments.
2. **Make the declared copy, and check the arguments against it.** The
   arguments are checked as for `Pair[float, str | None](1.5, None)`, so
   `None` passes as a `str | None`, as mypy and pyright accept it; an
   argument the copy does not take is E0404 at the argument.

## Decision

Option 2. Where a copy of the generic class a call names is declared,
the call makes that copy, whether the class is named alone or through
its module. Only the call that names the class takes the copy; a call
in its arguments takes its own expected type or none.

A built-in type passed as a `Callable` with no parameters, such as `list`
where `Callable[[], list[int]]` is declared, makes the empty value of the
declared result, so `Table(list)` above makes a `list[int]` for a row.

## Consequences

- `defaultdict(list)`, `defaultdict(int)` and a generic class of the
  program called without the arguments that give its types are accepted
  where the copy is declared (LIB-35).
- An argument of another type than the declared copy takes is reported
  at the argument, not at the assignment.
- The rule for `frozendict(...)` is this rule for one class.

## Related requirements

GEN-19, GEN-01, DAT-18, FUN-14, LIB-35, ADR-0028, ADR-0141.
