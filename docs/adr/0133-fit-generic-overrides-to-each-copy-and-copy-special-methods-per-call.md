# ADR-0133: Fit generic overrides to each copy and copy special methods per call

## Status

Accepted

## Date

2026-11-26

## Context

GEN-16 asks for type parameters in four places TyPy refused them before 0.13:
on a method that overrides or is overridden by one with other type parameters,
or in a generic class; on a class method called through an instance; on a
special method; and on a property. CPython erases the type parameters, so each
of these runs whatever values a call passes. TyPy makes a copy of a generic
function for each set of type arguments a call gives (ADR-0023), and a call
through a base reaches an override through the class's method table, where each
copy of a generic method has a place under the key `name[arguments]` (GEN-09).

Before 0.13, an override shared that key only when it had as many type
parameters as the base method, in classes that are not generic, and was held
alike in memory. A class method was reached through an instance by a bridge
(ADR-0037), which cannot name a copy. A special method is called by an
operator, a subscript or `in` with values, and by the runtime's slots with
none; a property is read with no value at all. GEN-01 refuses a type parameter
that no argument gives.

## Options considered

1. **Check each override against the base once, at the class.** Refuse any
   pair that a single comparison cannot settle. This is the rule before 0.13,
   and it refuses valid Python such as a method without type parameters that
   overrides a generic one for the types it is called with.
2. **Fit each override to each copy of the base's method.** When a call makes
   a copy of the base method, each override takes the types the copy's
   signature gives its own type parameters, or its defaults, is checked against
   the copy, and takes the copy's key, through an adapter when it is held
   otherwise. A pair that does not fit is reported for the copy that needs it.
3. **Erase the type parameters to `object`.** One copy for `object` serves every
   call. Results lose their types, so `pair(1)[0] + 1` would be refused where
   CPython runs it.

For special methods and properties: copy for each call that passes values, as
any generic method is (option 2's per-call rule), and give a type parameter that
no value can give its default, as GEN-06 defaults do for functions.

## Decision

Option 2. The checker defers an override it cannot settle at the class to the
copies: `Program::make_override_copies` solves the override's type parameters
from the base copy's parameters and result, after the type arguments of the
copy of a generic class it belongs to, checks it with the override rules of
CLS-04, and holds it under the copy's key. A method without type parameters, or
one held otherwise, is held through an adapter, so one function never has two
places in a table. A generic method that overrides one without type parameters
keeps the types the base's signature gives, for each copy of a generic class
separately.

A class method with type parameters called through an instance gets a bridge
for each copy a call asks for, in the class the call is typed at and in each
class derived from it, under the same key, so `cls` is the object's class.

A special method that an operator, a subscript or `in` calls with values is
copied for the types of those values. The `equal` and `order` slots, which
lists, sets, dicts and sorts call, run the copy for the class's own instances
through the comparison bridge (ADR-0038). A property, and a special method that
takes no value whose type names its type parameters, such as `__len__` or
`__str__`, gives each type parameter its default; one without a default is
E0404.

## Consequences

- `class Plain(Base): def pick(self, item: int) -> int` overriding
  `def pick[T](self, item: T) -> T` is accepted, and a call through `Base` with
  a `str` is E0404 at `Plain.pick`, which CPython would pass the `str`.
- `R(1) + "a"` and `R(2) + 3` run two copies of `__add__[U]` and give a
  `list[str]` and a `list[int]`.
- A program whose property names a type parameter writes a default, which needs
  Python 3.13 (GEN-06); the message says so.
- An override that no call through the base reaches is never checked against a
  copy, as CPython never compares it.

## Related requirements

GEN-16, GEN-01, GEN-06, GEN-09, CLS-04, CLS-07, CLS-25, ADR-0023, ADR-0028,
ADR-0037, ADR-0038.
