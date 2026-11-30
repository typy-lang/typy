# ADR-0151: Run re as CPython's engine in typed Python over text

## Status

Accepted

## Date

2026-11-27

## Context

CPython's `re` parses a pattern and compiles it to a list of code words
in Python (`re._parser`, `re._compiler`), and runs the code in C
(`Modules/_sre`). The engine, `SRE(match)` in `sre_lib.h`, backtracks
with a stack of contexts of its own and resumes each operator at a
label, so the order of its trials, the groups of a match and its
`lastindex` follow from that code. A pattern and the text it matches
are both `str` or both `bytes`, and `Pattern` and `Match` are generic
over the two. LIB-35 asks for `re` in typed Python that CPython also
runs.

TyPy refuses a package whose modules import each other (E0422), where
CPython runs it. It reads `str | Any` as `str`, so a group typed as
typeshed types it, `AnyStr | MaybeNone` with `MaybeNone` an alias of
`Any`, could not hold `None`. An enum member's value is a literal, and
a flag member of value 0 is planned for 0.13 (CLS-47).

## Options considered

1. **CPython's engine in typed Python.** The parser and the compiler
   are ported as they are, and `SRE(match)`, `SRE(search)` and
   `SRE(count)` become one loop each, the labels of the C code being
   the modes of the loop and the contexts objects on a list.
2. **CPython's engine in the runtime, in Rust.** It would run faster,
   but it is a second engine in another language, reached through
   `_typy` on each match, and it does not run under CPython, which
   LIB-35 asks of the module.
3. **Another algorithm**, such as an automaton without backtracking.
   It cannot give CPython's groups, backreferences and lookaround.

## Decision

Option 1. `re` is six modules: `re` and the private `_re_constants`,
`_re_casefix`, `_re_parser`, `_re_compiler` and `_re_engine`, at the top
of the standard library, since a package's modules may not import each
other. The parser, the compiler and the engine read `str`: a pattern
or a text of `bytes` is decoded as latin-1, one character for each
byte, as CPython's own parser reads a pattern, and a match slices the
text it was given. `Pattern[T]`, `Match[T]` and the module's functions
are generic over `T: (str, bytes)`.

A group that may not have matched is `Any`, as typeshed's `MaybeNone`
is: `group`, `__getitem__`, `groups`, `groupdict`, `split` and `findall`
give `Any`. `re.error` is the class `error`, Python 3.12's name;
`PatternError` and `prefixmatch` come with the names later versions
add (LIB-32), and `NOFLAG` is the constant `RegexFlag(0)` until a flag
member may be 0 (CLS-47). A `\N{name}` escape raises `re.error` that
names its plan, since TyPy has no table of Unicode character names
when a program runs (LIB-44).

## Consequences

- A match, its groups, `lastindex`, the errors of a bad pattern and
  the printout of `re.DEBUG` are CPython 3.15's: CPython's `re_tests`
  and random patterns give the same results under both.
- A long text cannot exhaust the stack: a match of 200,001 characters
  backtracks through objects on the heap.
- On a mix of `findall`, `sub`, a tokenizer loop and a search that
  ignores case over 200 KB of text, a release build takes 0.53 s and
  CPython's C engine 0.07 s; the same Python under CPython takes 2.9 s.
- A text of `bytes` is decoded on each call, which costs a copy of it.
- An uncaught `re.error` names `_re_constants.error` where CPython names
  `re.error` or `re.PatternError`.
- `Pattern` and `Match` have no `__copy__` and `__deepcopy__`, planned
  after 1.0 (CLS-07), and the `DeprecationWarning` of Python 3.13 for
  `count`, `maxsplit` and `flags` passed by position comes with
  `warnings` (LIB-38).

## Related requirements

LIB-35, LIB-32, LIB-38, LIB-44, CLS-07, CLS-47, ADR-0119.
