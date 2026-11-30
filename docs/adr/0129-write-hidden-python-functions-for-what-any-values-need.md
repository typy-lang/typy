# ADR-0129: Write hidden Python functions for what `Any` values need

## Status

Accepted

## Date

2026-11-25

## Context

A value held as `Any` supports every operation, bound when the program runs
(TYP-25). ADR-0125 to ADR-0128 cover operators, containers, conversions to a
type a class test decides, conversions to containers of such items, and calls
of the program's functions and classes. Some uses were still refused:

- a built-in function, type, exception class or method held as `Any`, such as
  `key = len` kept in a `dict[str, Any]`;
- an exception class, an enum, a dataclass with a field factory, a protocol, an
  abstract class or a generic class held as `Any` and called;
- an `Any` value converted to a container of union items or of fixed tuples, to
  a fixed tuple, or to a `Callable`;
- `sum` of instances whose class defines `__add__` or `__radd__`;
- `isinstance` and `issubclass` with classes held as `Any`, `del` and slice
  assignment through `Any`, `{**mapping}` of an `Any` mapping, `%` of `Any`
  values, a `key` held as `Any`, and an `Any` argument where a built-in reads a
  typed one.

Most of these need code that depends on the types of the program, which the
runtime does not know, and the checker already checks Python syntax it writes
itself, as the adapters of ADR-0077 and the boxed entries of ADR-0128 show.

## Options considered

1. **Hidden Python functions.** For each need, the checker writes a function
   in Python syntax and checks it as the program's own: a conversion of an
   `Any` value to a declared type, an entry that runs a built-in with the
   arguments of a call through `Any`, a dispatcher of calls, and an adder for
   `sum`. The bodies use only operations an `Any` value already supports, so
   each runs as typed code does. They are checked in a module that binds no
   name, so a program's own `len` or `isinstance` never takes the place of the
   built-in.
2. **Runtime code for each need.** The runtime would build a union item, a
   fixed tuple and an adapter from descriptors the compiler emits, construct
   each built-in type from objects, and call class methods from tables the
   compiler fills. Each is new runtime code of its own, with its own layout
   rules to keep in step with the lowering.

## Decision

Option 1, chosen by the project on 2026-11-25. The runtime gains only what no
Python body can do: `isinstance` and `issubclass` of classes known when the
program runs, `del` and slice assignment of a collection, `{**mapping}`, the
power of two integers with a sign known when the program runs, objects in
`%` formatting, and the call of the adder from `sum`.

- A built-in held as `Any` is a hidden function that takes the arguments of a
  call as a list and a dict, as a boxed entry does, so it is its own boxed
  entry. It checks the keywords and counts the arguments with CPython's
  messages where they agree across CPython 3.12 to 3.15, and its value is
  written as CPython writes the built-in.
- A call of an `Any` value runs the program's dispatcher, which tests the
  callee against each built-in type and exception class the program reads as
  a value, and passes any other callee to the runtime.
- A class held as `Any` has a boxed constructor of its kind: an enum finds its
  member, an exception class without `__init__` takes any positional
  arguments, a dataclass calls a field's factory only for a field the call
  leaves out, and a protocol, an abstract class and a generic class raise
  `TypeError`. A generic class raises because TyPy makes a copy of it for each
  set of types, and a call through `Any` names none.
- A conversion the runtime does not make is a hidden function of the target
  type, which makes a new value: a container of union items or fixed tuples
  is always a copy, unlike a container ADR-0127 passes as the same object.
- A function only the compiler writes adds no frame to a traceback, as
  CPython adds none for what it does in C.

## Consequences

- Every operation an `Any` value supports in CPython runs in TyPy, with the
  differences these records list.
- A container of union items or fixed tuples converted from `Any` is a copy, so
  a change made through the declared type does not reach the `Any` value.
- A generic class held as `Any` cannot be called; it is called by name.
- A call through `Any` that does not fit a built-in raises `TypeError`, whose
  words may differ from CPython's where CPython words its built-ins apart.
- A program that uses these features carries one small hidden function for
  each conversion type, each built-in held as `Any`, and the dispatcher.

## Related requirements

TYP-25, FUN-08, CLS-15, CLS-44, ADR-0077, ADR-0125, ADR-0126, ADR-0127,
ADR-0128.
