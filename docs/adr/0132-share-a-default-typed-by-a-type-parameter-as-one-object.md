# ADR-0132: Share a default typed by a type parameter as one object

## Status

Accepted

## Date

2026-11-26

## Context

GEN-11 asks for an attribute default of a generic class whose annotation names
a type parameter of the class, such as `last: T | None = None` in
`class Box[T]`. CPython runs the class body once, so one value is the default
of every instance, of every type the program uses the class with. TyPy makes a
copy of the class for each set of type arguments (ADR-0023, ADR-0028), and a
default is held in one module variable, `Box.last`, that every copy shares
(ADR-0024). One variable cannot have the type of each copy, since an
`int | None` and a `str | None` are held otherwise in memory.

PEP 526 gives a `ClassVar` no type parameter. mypy accepts a default typed by a
type parameter only when its value has the declared type for every argument,
which in practice means a constant such as `None`.

## Options considered

1. **One shared `object`.** The module variable holds the default as an
   `object`, and each copy's new instance reads it through the checked
   conversion an `Any` value takes to a declared type (ADR-0125). The default
   is one value, as in CPython.
2. **A variable for each copy.** Each copy holds a default of its own type,
   assigned where the class statement runs. A default every instance shares,
   such as a list, would then be one object for each type rather than one for
   all.
3. **The default evaluated for each instance.** A new instance evaluates the
   expression itself. A list default would no longer be shared at all.

## Decision

Option 1, for a default that is a constant of the declared type, checked with
the type parameters opaque, as mypy checks it. A default that is not a
constant, such as `[]`, is refused with E0408: every copy would share it, and
CPython would share it among the instances of every type, which no copy's type
can describe. A `ClassVar` that names a type parameter is E0408, as PEP 526 has
it. A read through the class, `Box.last`, gives the `object`.

## Consequences

- `last: T | None = None` and `label: str | T = "none"` are accepted, and a
  new instance holds the default as its copy's type.
- A constant cannot hold a value of a type the copy lacks, so the conversion
  never raises; it costs one test of the value's class for each instance made.
- A program that wants a list default for each instance assigns it in
  `__init__`, as the message says.

## Related requirements

GEN-11, GEN-08, CLS-11, ADR-0023, ADR-0024, ADR-0028, ADR-0125.
