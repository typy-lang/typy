# ADR-0135: Narrow to a view of every copy of a generic class

## Status

Accepted

## Date

2026-11-26

## Context

GEN-14 asks `isinstance(x, Box)` and a class pattern `Box(...)` to narrow a
value of a base's type, or of `object`, when `Box` is a generic class.
CPython has one class `Box`, so the narrowed value reads `x.item` and calls
`x.first()` whatever was put in it. TyPy makes a copy of `Box` for each set of
type arguments (ADR-0028), each with its own layout: an `int` item is held in
place in `Box[int]` and as an address in `Box[str]`. Which copy an object is
of is known only when the program runs, and the copies are known only once
every module is checked.

## Options considered

1. **Narrow to `Any`.** Every operation on the value is bound when the program
   runs (ADR-0125). A member not typed by a type parameter, such as
   `count: int`, would lose its type, and a site lists only the copies made
   before it is checked.
2. **Narrow to a view, `Box[Any]`.** The value's type is the generic class
   with `Any` for each type parameter. A member keeps its declared type, with
   each type parameter read as `Any`. Each read, assignment and call goes
   through a dispatcher for the member, whose body is written once every copy
   is known: a switch over the copies by the object's class.
3. **Keep the type.** The value keeps its base's type inside the test, as
   before 0.13; the program cannot read `Box`'s members.

## Decision

Option 2, as decided for 0.13: a member typed by a type parameter is bound
when the program runs, and the others keep their types. The dispatcher takes
the object as an `object`, tests it against each copy's type object, which a
class derived from a copy passes too, and uses the copy's member, an `Any`
argument converted through the test of a cast. A method with type parameters
of its own, or a static method, is refused through a view, since the copy of
it a call needs is chosen by the copy the value is of.

## Consequences

- `value.count + 1` is an `int` and `value.first()` an `Any` value inside
  `if isinstance(value, Box):`.
- Assigning an attribute typed by a type parameter through a view converts the
  value to the copy's type, so `Box[str]` given an `int` raises `TypeError`
  where CPython stores it.
- The comparison methods of a generic dataclass derived from a dataclass,
  which test `isinstance(other, ...)`, are accepted.
- Each use through a view costs a test for each copy before the object's.

## Related requirements

GEN-14, GEN-03, TYP-25, ADR-0023, ADR-0028, ADR-0125.
