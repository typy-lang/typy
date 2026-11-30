# ADR-0126: Check a write through `Any` by the item kind a collection records

## Status

Accepted

## Date

2026-11-24

## Context

A list, a dict and a set of the runtime record how they hold their items:
an `int` word, the bits of a `float`, a `bool`, an object pointer, a tuple
laid out by a descriptor, or an optional or a union of these. They do not
record the class of an object item, so a `list[str]` and a `list[Node]`
look alike when the program runs. Typed code reads an item by the layout
its static type gives (STD-04), so a write that puts a `Node` into a
`list[str]` would break memory safety.

Through an `Any` value (TYP-25, ADR-0125), the program may write into a
collection whose static type no code at that site knows, as in
`box: Any = names` followed by `box.append(item)`. CPython accepts any
item there.

## Options considered

1. **Check a write by the item kind.** A collection declared with `Any`
   or `object` items, and a display built where `Any` is expected, takes
   any value. A collection of `int`, `float` or `bool` items takes a value
   of that type. A write through `Any` into a collection of `str`, of
   instances or of other collections raises `TypeError`.
2. **Record the item types in every collection.** Each list, dict and set
   carries a descriptor of its item types, and a write through `Any`
   raises only when CPython's types are wrong. Eight bytes more for each
   collection, a descriptor made at each place a collection is made, and a
   change to the whole runtime.
3. **Read only through `Any`.** Reads, iteration and `len` work, and every
   write into a built-in collection through `Any` raises `TypeError`,
   unless the collection was declared with `Any` or `object` items.

## Decision

Option 1, chosen by the project on 2026-11-24.

- A collection whose items are declared `Any` or `object` holds each item
  as an object, under the item kind `Any`, and takes any value through any
  path.
- A list, dict or set display, and a comprehension, built where `Any` is
  expected, such as `data: Any = [1, 2]`, is built with `Any` items.
- A write through `Any` into a collection whose item kind holds `int`,
  `float` or `bool` values, or optional ones, takes a value of that type
  and raises `TypeError` for any other.
- A write through `Any` into a collection of object items of one declared
  type, such as `str`, a class or another collection, raises `TypeError`,
  where CPython goes on.
- A read through `Any` gives the item as an object, boxed by its kind.

## Consequences

- Memory safety holds: typed code never reads an item of a type its
  declaration does not allow.
- Typed code pays nothing; the item kind is already recorded.
- A program that writes through `Any` into a typed collection of objects
  raises `TypeError` where CPython goes on, as a wrong cast does
  (ADR-0091). Programs that keep heterogeneous data declare it with `Any`
  items, as typed Python does.

## Related requirements

TYP-25, STD-02, STD-04, NFR-07, ADR-0091, ADR-0125.
