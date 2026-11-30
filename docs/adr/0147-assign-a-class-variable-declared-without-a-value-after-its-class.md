# ADR-0147: Assign a class variable declared without a value after its class

## Status

Accepted

## Date

2026-11-27

## Context

CPython's `datetime` gives its classes constants that are instances of
the class: `date.min = date(1, 1, 1)`, `timedelta.resolution`,
`timezone.utc`. A class cannot make its own instance inside its body,
so the module assigns them after the `class` statement. TyPy took a
class variable only with a value in the class body (CLS-11), so
`min: ClassVar[date]` without one was E0408.

A class variable is a module variable named after its class,
`date.min`, assigned where the class body gives its value (ADR-0024).
A module variable declared without a value is unbound until the module
assigns it: a function that reads it before then raises `NameError`,
and a read at module level before it is E0306 (TYP-12).

## Options considered

1. **Keep CLS-11.** `datetime` keeps its constants in module variables
   of its own, and `date.min` is E0412.
2. **A class variable declared with `ClassVar[T]` and no value, held as
   the module variable `Class.name` of type `T`, declared and unbound.**
   `Class.name = value` at module level assigns it, as it assigns any
   class variable (CLS-25). A read before that raises CPython's
   `AttributeError` in place of `NameError`.

## Decision

Option 2. `name: ClassVar[T]` without a value, also written as the
string `"ClassVar[T]"` where `T` is the class itself, declares a class
variable of type `T` that the module assigns after the class statement.
A function that reads it before the module assigns it raises
`AttributeError: type object 'Class' has no attribute 'name'`; a read
at module level before the assignment is E0306, as for a module
variable.

## Consequences

- `datetime` keeps its constants on its classes (LIB-35).
- A read through an instance before the assignment raises the same
  message, where CPython says `'Class' object has no attribute 'name'`.
- A class variable whose annotation names a type parameter of its class
  still needs a value in the body (GEN-11).

## Related requirements

CLS-51, CLS-11, CLS-25, TYP-12, LIB-35, ADR-0024.
