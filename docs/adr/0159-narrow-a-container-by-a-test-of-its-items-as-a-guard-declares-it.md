# ADR-0159: Narrow a container by a test of its items as a guard declares it

## Status

Accepted

## Date

2026-11-28

## Context

ADR-0114 turns a call of a `TypeGuard[T]` or `TypeIs[T]` function into
the `isinstance` test of its argument against `T`, and narrows only what
the test bears out. `T` is a type a test of the value's class tells
apart. TYP-37 adds a `T` such as `list[int]`, and a method whose result
is a guard.

TyPy holds a list by the item kind its type gives: a `list[int]` holds
numbers, a `list[object]` holds objects. A list records its item kind,
and an `Any` value converts to a declared container as the same object
when its items are held as declared, and as a new container otherwise
(ADR-0127). PEP 647's own example narrows a `list[object]` parameter to
`list[str]`:

```python
from typing import TypeGuard


def all_words(values: list[object]) -> TypeGuard[list[str]]:
    return all(isinstance(value, str) for value in values)
```

CPython narrows the same list. TyPy cannot read a `list[object]` as a
`list[str]` without a copy, and a list built as `list[str]` never is a
`list[object]`.

## Options considered

1. **Narrow every container by a copy.** A write through the narrowed
   name would change the copy, which CPython does not make.
2. **Narrow an `object` or `Any` value by the test of the conversion
   ADR-0127 makes, and store the converted container in the variable
   where the call is true; refuse a parameter whose declared type never
   holds `T` as the same object.** The narrowed name is the container
   CPython's is whenever the items were held as declared, and the rest
   of the function sees what the branch wrote.
3. **Trust the guard for containers.** A list of strings read as a
   `list[int]` reads memory wrongly.

## Decision

Option 2.

- **Targets.** `T` may be a list, a set, a dict or a `tuple[T, ...]`
  whose item types the runtime tests (ADR-0127), besides the types a
  class test tells apart. Any other `T`, such as a protocol or a copy of
  a generic class, is E0202: no test of a value tells whether it is one.
- **The parameter.** A guard's first parameter, after the instance or the
  class for a method, must be able to hold a `T` as the same object:
  `object`, `Any`, or a type with `T` among its members. Any other, such
  as `list[object]` for `list[str]`, is E0202 at the parameter.
- **The test.** For an `object` or `Any` argument, the test is
  `typy_rt_container_is`: the value is the container `T` describes and
  holds its items as `T` declares them, each object item passing its
  class test (`MemberTest::Container`). For any other argument, such as
  `int | list[int]`, the class test of ADR-0114 decides.
- **The conversion.** Where the call is true, the variable first takes
  its value converted to `T` as an `Any` value converts, then the test
  runs: a container whose items were held as declared stays the same
  object, and one of open items, such as one built through `Any`, is
  replaced by a new container of `T`. An item that is not of `T` raises
  the conversion's `TypeError`.
- **Methods.** An instance or a class method's guard narrows its first
  argument after the instance or the class, and a static method's its
  first argument, as PEP 647 reads them.
- **Writes.** An item or an attribute assigned through a variable a test
  narrowed is assigned as the narrowed type takes it, so a write in the
  branch is typed.

## Consequences

- PEP 647's example with a `list[object]` parameter is refused with
  help: declare the parameter `object`, or build a new list from the
  items that pass the test.
- A guard of a container built through `Any`, such as parsed JSON, gives
  the variable a new container of `T` where the call is true. Another
  name that holds the old container no longer sees the variable's
  changes, as an `Any` value's conversion already does (ADR-0127).
- A guard that returns `True` for a container whose items are not of
  `T` raises the conversion's `TypeError`, which names the item's type
  rather than the function.
- The test of a container costs a pass over its object items, and none
  for a container of `int`, `float` or `bool` items.

## Related requirements

TYP-37, TYP-31, TYP-25, ADR-0114, ADR-0127.
