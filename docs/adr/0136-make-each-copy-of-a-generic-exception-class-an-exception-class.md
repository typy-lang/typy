# ADR-0136: Make each copy of a generic exception class an exception class

## Status

Accepted

## Date

2026-11-26

## Context

GEN-12 asks for a generic class with an exception class as its base, such as
`class Failure[T](Exception):`. TyPy holds an exception as an exception object
(EXC-01, ADR-0024), and a copy of a generic class as an instance of a class of
its own whose type object names the generic class as its base (ADR-0028).
Before 0.13 a generic exception class was E0201, since its copies were made as
instance classes, which `raise` and `except` do not take.

## Options considered

1. **Copies that are exception classes.** A copy of a generic exception class
   is an exception class of its own, with the generic class's chain of bases
   and built-in exception class, and the generic class as its base at run time,
   as for any copy. `except Failure` names the generic class's type object,
   which every copy derives from, and binds some copy of it, the view of
   ADR-0135.
2. **Box the type parameter's attributes.** One exception class for every copy,
   each attribute of a type parameter's type held as an object, as ADR-0028
   set aside for instances.

## Decision

Option 1. `ProgramException` records the generic class and the type arguments
of a copy, `Any` for each in the view. A class derived from a copy of a generic
exception class is an exception class too. `isinstance` with the generic class
narrows an exception to the view, and a copy is raised by the arguments of its
`__init__` or named with its type arguments, `Failure[int](7, 1)`.

## Consequences

- `raise Failure("bad", 3)` and `except Failure as error:` run as in CPython;
  `error.detail` is an `Any` value and `error.code` an `int`.
- A generic exception class whose `__init__` takes no value of its type
  parameter, such as one without an `__init__` of its own, cannot be raised
  without naming the copy, since no argument gives the parameter (GEN-01).

## Related requirements

GEN-12, GEN-14, EXC-01, ADR-0024, ADR-0028, ADR-0135.
