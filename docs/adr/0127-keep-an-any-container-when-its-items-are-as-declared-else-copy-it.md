# ADR-0127: Keep an `Any` container when its items are as declared, else copy it

## Status

Accepted

## Date

2026-11-25

## Context

An `Any` value reaches a place declared as a container of item types, as
in `numbers: list[int] = data["values"]` where `data: Any`, or as the
argument of a parameter of type `dict[str, float]` (TYP-25). CPython binds
the object as it is; a later use finds out whether its items fit.

A container of the runtime records how it holds its items (ADR-0126): a
list built by typed code as a `list[int]` holds `int` words, while one
built where `Any` is expected, such as data read from JSON, holds objects
under the open item kind. Typed code reads an item by the layout its
declaration gives (STD-04), so it cannot use a container of open items as
a `list[int]`, and it cannot trust a container of object items to hold
`str` objects only because its kind is "object": a `list[str]` and a
`list[Node]` look alike when the program runs.

Before this decision such a conversion was E0405.

## Options considered

1. **The same object, else a copy.** A container whose item kind is the
   declared one, and whose object items each pass the test of the declared
   item type, is passed as the same object, so aliasing stays as in
   CPython. Any other container of the declared kind is copied into a new
   typed container, each item converted as an `Any` value converts to the
   item type. A value of another kind raises `TypeError`.
2. **The same object, else `TypeError`.** Aliasing never differs from
   CPython, but code that reads JSON-like data into typed containers fails
   where CPython goes on.
3. **Always a copy.** One rule, but every conversion copies, and aliasing
   differs from CPython even for containers typed code built.
4. **Keep refusing.** Move the conversion to a later release.

## Decision

Option 1, chosen by the project on 2026-11-25.

- A list, a set, a dict or a `tuple[T, ...]` held as `Any` converts to a
  declared container of the same kind.
- It is the same object when its item kinds are the declared ones and,
  for items held as objects, each item passes the test of its declared
  type: the class of a `str`, a `bytes` or an instance, and this rule
  again for a nested container.
- Otherwise it is a new container of the declared types, of the items
  converted in order, each as an `Any` value converts to its declared
  type: CPython's value, checked, with `TypeError` for an item that does
  not fit, such as `Any holds str, not int`.
- A container of open items is always copied, since a write through
  another `Any` name may put any value into it later (ADR-0126).
- A value of another kind, such as a tuple where a list is declared,
  raises `TypeError`, as a wrong cast does (ADR-0091).

## Consequences

- Containers built by typed code keep their identity through `Any`, so a
  change made through either name shows through the other, as in CPython.
- A container of open items, such as JSON-like data, converts with
  CPython's values, but the new container is a different object: a write
  through the old `Any` name no longer shows through the new one. The
  reference says so.
- An item that does not fit raises at the conversion, where CPython would
  raise at a later use or never; the error names the types.
- The test of object items costs one pass over the container; containers
  of `int`, `float` or `bool` items need none.

## Related requirements

TYP-25, STD-02, STD-04, ADR-0091, ADR-0125, ADR-0126.
