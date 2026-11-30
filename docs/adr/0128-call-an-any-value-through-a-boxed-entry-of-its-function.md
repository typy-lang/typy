# ADR-0128: Call an `Any` value through a boxed entry of its function

## Status

Accepted

## Date

2026-11-25

## Context

A program may call a value it holds as `Any`, such as a callback kept in a
`dict[str, Any]` (TYP-25). CPython calls whatever the value is. TyPy calls a
function value through the code its descriptor gives, with each argument
held as the function's parameter types say (FUN-05, ADR-0060), so a call
whose callee is known only when the program runs has no layout to pass its
arguments in. Before this decision such a call was E0401.

## Options considered

1. **A boxed entry for every function value.** The compiler gives each
   function, nested function, `lambda` and adapter it makes a value of a
   second entry, which takes the arguments as a list of objects and the
   keywords as a dict of objects, binds them to the parameters as CPython
   binds them, converts each to its parameter's type as an `Any` value
   converts, calls the function and gives its result as an object. A call
   of an `Any` value goes through the entry its function object names.
2. **An identity switch.** At each call site, compare the value with each
   function and class of the program whose signature takes the call, and
   call the one it is. Nothing is added to a function, but a nested
   function, a `lambda` and a bound method, made anew each time, match
   none, and raise where CPython calls them.

## Decision

Option 1, chosen by the project on 2026-11-25.

- A program that calls an `Any` value gets a boxed entry for each function
  it makes a value of; a program that calls none gets none.
- The entry binds the arguments as CPython does, with CPython's
  `TypeError` for a call that does not fit, such as `f() missing 1
  required positional argument: 'b'`, then converts each argument to its
  parameter's type, raising `TypeError` for one of another type, such as
  `Any holds str, not int` (ADR-0125, ADR-0127).
- A value that is not a function raises `TypeError: 'int' object is not
  callable`.

## Consequences

- Callbacks, nested functions and `lambda`s held as `Any` are called as
  CPython calls them.
- A program that calls an `Any` value carries one more small function for
  each function it uses as a value.
- An argument of another type than its parameter's raises where CPython
  would go on, as any `Any` value converted to a declared type does.
- A class, an instance with `__call__`, and a built-in function or type
  held as `Any` are called through entries of their own, a later step of
  TYP-25.

## Related requirements

TYP-25, FUN-05, EXP-17, ADR-0060, ADR-0125, ADR-0127.
