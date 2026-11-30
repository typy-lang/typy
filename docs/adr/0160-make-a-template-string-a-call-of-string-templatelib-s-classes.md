# ADR-0160: Make a template string a call of string.templatelib's classes

## Status

Accepted

## Date

2026-11-28

## Context

A template string, `t"Hi {name}"` (PEP 750), evaluates to a
`string.templatelib.Template` from Python 3.14 (LEX-12). The template
holds its strings, with one string more than interpolations, and an
`Interpolation` for each field: the value, the text of the expression as
written, the conversion and the format specification, evaluated to a
`str`. CPython writes the two classes in C; `string.templatelib` names
them and adds `convert`.

TyPy writes the standard library modules it gives in typed Python
(LIB-27, ADR-0119), and gives `frozendict` through a hidden import of the
module that writes it (ADR-0123). A field's value may be of any type, and
one template holds values of several.

## Options considered

1. **Write `Template` and `Interpolation` in typed Python, and make the
   parser turn each template string into a call of them**, through a
   hidden import of `string.templatelib`. A value is held as an `object`.
2. **Give template strings a node of their own** that the checker and
   lowering build a template from. Every phase learns a new expression for
   what a call already says.
3. **Write the classes in the runtime, in Rust.** They would be faster to
   make, but a second implementation of what typed Python can say.

## Decision

Option 1.

- `string/templatelib.py` gives `Interpolation`, `Template` and
  `convert`. `Template(*args)` joins the strings that follow one another
  and puts an empty string between two interpolations, as CPython's does;
  `strings`, `interpolations`, `values`, iteration, which leaves out
  empty strings, `+` and `repr` are CPython's. `+` of another type raises
  CPython's `TypeError`.
- The parser turns `t"..."` into `<template>(...)` of its literal text and
  an `<interpolation>(value, expression, conversion, format_spec)` for each
  field, and adds `from string.templatelib import Template as <template>,
  Interpolation as <interpolation>` after the module's docstring. The
  names hold `<`, so no program can write them.
- The expression's text is the source from the brace to the first `=`,
  `!`, `:` or `}` after the expression, spaces kept. `{x=}` puts its text
  into the strings and takes the conversion `r` when it has no format
  specification. A format specification becomes an f-string, evaluated to
  a `str`.
- A template string below the Python floor 3.14 is the parser's E0103, and
  so is CPython's `SyntaxError`. `string.templatelib` is no module below
  3.14, E0206, as CPython has none.

## Consequences

- Template strings need no new expression in the checker or lowering, and
  the classes are typed Python CPython also runs.
- A value is boxed as an `object`, so a program reads it back through a
  test of its type, as `isinstance` gives one.
- `str + Template` is refused when the program is compiled, where CPython
  raises `TypeError` when it runs, since `str` takes no `Template`.

## Related requirements

LEX-12, LIB-27, ADR-0119, ADR-0123.
