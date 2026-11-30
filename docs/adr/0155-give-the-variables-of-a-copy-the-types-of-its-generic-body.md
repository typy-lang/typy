# ADR-0155: Give the variables of a copy the types of its generic body

## Status

Accepted

## Date

2026-11-27

## Context

A generic function, and a function whose parameter is a protocol, is
checked once with its type parameters opaque, then compiled as one copy
for each set of type arguments the program reaches (ADR-0023). Each copy
is checked again, with the type arguments in place.

A variable without an annotation took its type from its first value in
each check. In the generic body, `measure = shape.area` of a `Shape`
protocol is a `Callable[[int], float]`, the protocol's method. In the
copy for a class `Square` whose `area` also takes `extra: int = 0`, it was
a `Callable[[int, int], float]`, since a `Callable` carries no defaults,
and `measure(2)` was refused, where CPython calls `Square.area` with the
default and mypy accepts the call. A type parameter bounded by a class,
with an override that adds a parameter with a default, gave the same
refusal.

## Options considered

1. Declare each variable of a copy without an annotation with the type the
   generic body gave it, with the copy's type arguments in place. The
   assignment then converts the value as any assignment to a declared
   variable does, through the method adapter (FUN-19).
2. Give only a method read as a value through a parameter whose type is a
   protocol or a bounded type parameter the bound's signature. Smaller,
   but `held = shape; held.area` would still differ.
3. Plan it for a later release and keep the refusal.

## Decision

TyPy uses option 1. While a generic body is checked with its type
parameters opaque, `note_generic_locals` keeps the type of each variable
of each of its functions that no annotation declares, by the place of the
function's definition and the variable's name, in
`Program::generic_locals`. A function nested in a generic one is the same
source in every copy, so its variables are kept the same way. When a copy
is checked, `declare_copy_locals` notes for each such variable that type,
each type parameter, and each instance of a generic class's own type,
replaced by the copy's type argument; the variable's first assignment
expects it, as an annotation's type is expected. A type that still names
a type parameter, as in a copy whose own types do, is not expected. A
body checked once for each constraint of a type parameter notes nothing,
since its variables' types differ by constraint.

## Consequences

- A copy's variables have the types the checked body gave them, so a
  copy accepts what its generic body accepts, as mypy checks it.
- A value of a class's method held where the protocol's or the base's
  method was checked goes through the method adapter, one call more.
- A variable that held the copy's own class in the copy now holds the
  bound's type where the body gave it that type, as a base's method that
  returns the base does; methods still dispatch to the class.
- One check reads every module, each after the modules it imports, so a
  copy of another module's generic function finds its body's types too.
- A `def`, an import or a loop binds as before: only an assignment's
  expected type changes.

## Related requirements

GEN-03, GEN-04, FUN-09, FUN-19
