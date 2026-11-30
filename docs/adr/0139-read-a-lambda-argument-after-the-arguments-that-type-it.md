# ADR-0139: Read a lambda argument after the arguments that type it

## Status

Accepted

## Date

2026-11-26

## Context

A `lambda` takes its parameter types from the `Callable` its context
expects (EXP-14), and so does a built-in function held as a value, such
as `len` (FUN-08). A call of a generic function solves its type
parameters from the types of its arguments (GEN-01). In
`heapq.nlargest(2, words, key=lambda word: len(word))` the key's result
type `K` is given by the `lambda` alone, and the `lambda` needs `T`, which
`words` gives. Before 0.13 the `lambda` was read without a context, and
the call was E0404, or E0203 for the `lambda`'s parameter.

## Options considered

1. **Ask for a `def` or an annotated variable.** A function's own
   signature solves the type parameters, but the most common way to pass
   a key is refused.
2. **Read the `lambda` after the other arguments.** Solve the type
   parameters from every other argument, then read the `lambda`, or the
   built-in function, with the parameter types they give, and take its
   result type as an argument type too.
3. **Infer the types of a `lambda`'s parameters from its body.** The body
   may call anything with them, so this is inference across expressions
   that TyPy does nowhere else.

## Decision

Option 2. A `lambda` or a built-in function given for a `Callable` whose
result names a type parameter is put aside while the other arguments are
read. Once they solve the types of its parameters, it is read with those
types, and its type joins the others for the last solve. The call is then
bound as before, which reads the value again in its final context, so the
first read is undone: the functions, copies, closures and cells it made
are taken back with their IDs.

## Consequences

- `mapped(words, lambda word: len(word))`, `mapped(words, len)` and
  `nlargest(2, words, key=len)` are accepted, with the result type the
  value gives.
- A call whose `lambda` parameter types no other argument gives is still
  E0404, as for any type parameter no argument gives.
- A `lambda` read this way is checked twice; its body is one expression, so the
  cost is small.

## Related requirements

GEN-01, EXP-14, FUN-08, LIB-27, ADR-0137.
