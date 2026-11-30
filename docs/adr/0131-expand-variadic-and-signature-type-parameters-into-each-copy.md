# ADR-0131: Expand variadic and signature type parameters into each copy

## Status

Accepted

## Date

2026-11-26

## Context

GEN-06 asks for PEP 646 type variable tuples, `def pack[*Ts](*args: *Ts)`,
PEP 612 parameter specifications, `def call[**P, R](f: Callable[P, R],
*args: P.args, **kwargs: P.kwargs)`, and PEP 696 defaults of type parameters,
`def first[T = int]`. TyPy makes one copy of a generic function or class for
each set of type arguments a program reaches (ADR-0023), and a copy holds no
type information when it runs.

A `Callable[[A, B], R]` holds its parameters' types only, each passed by
position. A function with a keyword-only parameter or a default becomes such a
value through an adapter (FUN-13). A parameter specification, though, stands
for a whole signature: a decorator written with `Callable[P, R]` returns a
function that callers still call with keywords and without its defaults, as
CPython lets them. The project settled on 2026-11-26 that `P` carries each
parameter's name, kind and default.

Defaults of type parameters are syntax from Python 3.13, so only a program
whose floor is 3.13 or later writes them.

## Options considered

1. **Expand into each copy.** A copy knows the types `*Ts` and `P` stand for,
   so its signature lists them as ordinary parameters: `*args: *Ts` with
   `Ts = (int, str)` becomes two positional-only parameters, and `args` the
   fixed tuple of them; `*args: P.args, **kwargs: P.kwargs` becomes the
   parameters of `P`, and `function(*args, **kwargs)` passes each by its kind.
   A `Callable` made from `P` keeps the names, kinds and defaults, so a call
   through it binds keywords and fills defaults where it is written.
2. **Pack the arguments when the program runs.** `*args: *Ts` stays one
   parameter holding a tuple, and `**kwargs: P.kwargs` a dict, each item
   boxed, with the callee unpacking them by name when it is called.

## Decision

Option 1.

- A type parameter has a kind, a type, a tuple of types or a signature, and
  may have a default. `*Ts` appears in `tuple[...]`, in `*args: *Ts` and in
  `Callable[[...], R]`; substituting it splices its types into the list. `P`
  appears in `Callable[P, R]`, `Callable[Concatenate[A, P], R]` and
  `*args: P.args, **kwargs: P.kwargs`.
- A call solves `*Ts` from the positional arguments that `*args: *Ts` takes,
  or from a fixed tuple or a `Callable` it is given; it solves `P` from the
  function, method, `lambda` or `Callable` value it is given, keeping each
  parameter's name, kind and default when the value has them. A parameter no
  argument solves takes its default, which may name an earlier parameter.
- A generic body is checked once, with `args` of `*args: *Ts` a tuple whose
  items are unknown, and `args` and `kwargs` of `P` usable only together, to
  call a `Callable[P, R]` or a function with the same `P`, as PEP 612 allows.
  Each copy is checked again with the expanded parameters.
- A `Callable` type may carry a signature: the names, kinds and defaults of its
  parameters. A call through such a value binds its arguments by that
  signature, fills each default left out, and calls the function with every
  argument in order. A value fits such a type when its own signature has the
  same names, kinds, types and defaults; a parameter the type passes by
  position only, such as one `Concatenate` adds, takes one of any name that a
  call may pass by position.
- A function that takes `*args` or `**kwargs` given for `P` would need its
  arguments bound when the program runs, as a call through a value that
  unpacks does; it is planned for 1.0 with that call (EXP-21).

## Consequences

- Decorators written with `Callable[P, R]`, and functions that pass their
  arguments on, keep the signature of the function they wrap.
- Each different signature or set of types makes one more copy; no argument is
  boxed or packed into a dict.
- A default of a type parameter needs the Python floor 3.13, as CPython's
  syntax does; the standard library modules, read at the program's floor, do
  not use them.

## Related requirements

GEN-06, GEN-01, GEN-03, FUN-06, FUN-13, EXP-21, ADR-0023, ADR-0081.
