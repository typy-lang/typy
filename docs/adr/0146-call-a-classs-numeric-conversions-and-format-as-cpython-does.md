# ADR-0146: Call a class's numeric conversions and `__format__` as CPython does

## Status

Accepted

## Date

2026-11-27

## Context

CPython's `float(x)`, `int(x)`, `round(x)`, `math.floor(x)`,
`math.ceil(x)`, `math.trunc(x)`, `divmod(x, y)` and formatting call
special methods of the object's class: `__float__`, `__int__`,
`__round__`, `__floor__`, `__ceil__`, `__trunc__`, `__divmod__` and
`__rdivmod__`, and `__format__`. `fractions.Fraction` (LIB-35) defines
them all. Before 0.13 TyPy planned them for after 1.0 (CLS-07), so
`float(fraction)` was E0404.

Formatting differs from the others: an f-string's field, or
`format(value, spec)`, of a value held as a base class, as `object` or
as `Any` must reach the `__format__` of the object's own class, and a
field without a specification calls `__format__("")` where the class
defines it, not `__str__`.

## Options considered

1. **Calls the checker writes, for every method.** `float(x)` of an
   instance becomes `x.__float__()`, which dispatches through the method
   table. A value held as `object` or `Any` is formatted by the runtime,
   which has no way to reach the method.
2. **A slot of the type object for each method.** Every conversion of
   every instance asks its class at run time, also where the checker
   knows the method.
3. **Checked calls for the numeric methods, a type object slot for
   `__format__`.** The numeric methods are called where the checker
   sees the instance, and through `Any` by the dispatch over the classes
   that define them; formatting, which the runtime does for every
   object, reads a `format` slot, as `str` reads the `str` slot.

## Decision

Option 3. A class may define the nine methods. `float()` and `int()` of
an instance call `__float__` and `__int__`, `round()` calls
`__round__` with the digits it is given, `math.floor`, `math.ceil` and
`math.trunc` call `__floor__`, `__ceil__` and `__trunc__`, the first
two rounding what `__float__` gives when the class lacks the method, and
`divmod()` calls `__divmod__` or `__rdivmod__` as an operator calls its
methods, giving way with `NotImplemented`. Through `Any`, `float()`,
`int()`, `round()` and `divmod()` dispatch over the classes that define
the methods; `math` takes no `Any` value (LIB-05).

The type object of a class with `__format__` has a `format` slot that
calls it. The runtime's formatting of an object calls the slot, so an
f-string's field and `format()` of an instance whose class, a base or a
class derived from it defines `__format__` format through the object's
own class, and so does a value held as `object` or `Any`, also without a
specification.

## Consequences

- `fractions.Fraction` is written as CPython's (LIB-35).
- A class derived from `dict` or `list` that defines `__format__` is held
  only as itself (CLS-49).
- A field of a value held as `object` or `Any` without a specification
  is formatted as `format(value, "")`, which is `str(value)` for every
  built-in type.

## Related requirements

CLS-50, CLS-07, CLS-49, LIB-05, LIB-35, TYP-25, ADR-0026.
