# ADR-0157: Hold a TypedDict value as a dict typed by its keys

## Status

Accepted

## Date

2026-11-28

## Context

A class derived from `typing.TypedDict` names the keys of a dict and the
type of each key's value (TYP-32). CPython makes no instances of it:
calling the class makes a plain `dict`, `type(value)` is `dict`, and
`isinstance` with the class raises `TypeError`. mypy types each key's
value by the class, and accepts a value where a `Mapping[str, object]`
is declared.

A TyPy dict holds one key type and one value type. A `TypedDict` value
holds values of several types under its keys.

## Options considered

1. Hold a value as a `dict[str, Any]`, each value boxed, and type each
   read and write of a key named by a `str` literal by the class. Every
   other operation sees the dict it is.
2. Hold a value as an instance of a class with a field for each key.
   Reads are fast, but `type(value)` would be the class, printing and
   comparing would differ from a dict's, and a value could not be passed
   where a mapping is declared without a copy.
3. Read the class as an alias of `dict[str, Any]`. Simple, but a key's
   value would be `Any` everywhere, so a misspelt key or a value of the
   wrong type would pass, where mypy refuses them.

## Decision

TyPy uses option 1.

- **The type.** `Type::TypedDict` names the class and the `TypedDict`
  classes it derives from; a value of a derived class is one of its
  base's. The keys, each with its type, whether a value must have it,
  from `total`, `Required` and `NotRequired`, and whether it is
  `ReadOnly`, live in the class's `ClassInfo`, as an instance's
  attributes do.
- **Held as a dict.** Lowering holds the value as a `dict[str, Any]`.
  `built_in_view` gives a value that type wherever an operation does
  not type it by a key: `len`, `in`, loops, `keys`, `items`, printing,
  comparing, and a mapping or `object` declared.
- **Keys.** A key named by a `str` literal reads its value as the key's
  type, converted from `Any` as TYP-25 converts, and takes a value of
  that type, boxed. `get`, `pop` and `setdefault` are typed the same
  way. A key of another form, a key the class does not name, a write to
  a `ReadOnly` key and `pop` or `del` of a required one are errors.
- **Making a value.** A call of the class with each key by keyword, or a
  dict display where the class is declared, is checked key by key and
  built as a dict display.
- **Refused.** `isinstance` with the class, which CPython refuses, and
  `clear` and `popitem`, which would remove required keys. The
  functional form, generic `TypedDict` classes and `**` in a call of a
  class are planned for 1.0 (TYP-41).

## Consequences

- A value is a CPython dict in every way the program can see.
- Reading a key converts its value from `Any`, a test of the value's
  type when the program runs, which a dict of one value type does not
  need.
- A `TypedDict` class's body holds only annotations; a method, a value
  or another statement there is an error, as CPython raises `TypeError`.
- Two unrelated `TypedDict` classes with the same keys are not one
  another's values; mypy's structural compatibility between them is not
  given.

## Related requirements

TYP-32, TYP-41, TYP-25
