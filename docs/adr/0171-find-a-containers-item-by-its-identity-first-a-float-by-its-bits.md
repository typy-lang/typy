# ADR-0171: Find a container's item by its identity first, a float by its bits

## Status

Accepted

## Date

2026-11-29

## Context

CPython's containers compare their items with `PyObject_RichCompareBool`,
which answers "equal" for one object before it calls `==`. So for
`x = float("nan")`, `x in [x]`, `[x] == [x]`, `(x,) == (x,)`,
`[x].count(x)` and a dict's lookup of the key `x` all find `x`, though
`x == x` is false. An instance whose `__eq__` returns false is found the same
way. The Language Reference defines `in` for the built-in containers as
`any(x is e or x == e for e in y)`.

TyPy compared the items of its containers with `==` alone. A float is a
value with no identity, so a NaN was never found where it was stored, and a
dict grew with each assignment to a NaN key. An instance whose `__eq__` is
false was never found either.

## Options considered

1. **Test identity first, and take two floats of the same bits for one
   object.** Objects compare by address; a float has no address, and the
   same bits are what one value stored twice keeps.
2. **Keep `==` alone,** and record the difference from CPython.
3. **Give floats identity,** holding each as an object. Every float would
   be allocated, against the speed of numeric code (NFR-21).

## Decision

Option 1, chosen by the project on 2026-11-29.

- The runtime's comparison of a container's items, `ItemType::equal` and
  `values_equal`, and the searches of the containers of `Any` values, call
  `same_or_equal`: the same address, or two `float` objects of the same
  bits, before `objects_equal`; two float items are the same when their
  bits or their values are equal (`same_float`).
- Generated code compares the items of tuples, in `==`, `<` and the others
  and in `in`, through `FunctionLowerer::same_or_equal`: the runtime's
  `typy_rt_float_same` for floats, and the address before `==` for objects
  of one type.
- `==` itself is unchanged: `x == x` is false for a NaN, and a class's
  `__eq__` decides for two instances, as in CPython.

## Consequences

- A NaN stored in a list, a tuple, a set or a dict is found where it is,
  and an instance whose `__eq__` is false is found in a container, as in
  CPython.
- Two NaNs made apart, such as `float("nan")` twice, have the same bits, so
  `float("nan") in [float("nan")]` is true in TyPy and false in CPython,
  where they are two objects. A program that tells two NaNs apart by
  identity cannot be written in TyPy, whose floats have none.
- Each comparison of two object items tests their addresses first, one
  compare before the call of `==`.

## Related requirements

EXP-07, DAT-02, TYP-25, NFR-21, ADR-0011.
