# ADR-0153: Plan every feature of standard Python for a release

## Status

Superseded by ADR-0161

## Date

2026-11-27

## Context

TyPy accepts only programs CPython runs, with CPython's meaning, and
rejects what it cannot compile with that meaning (STD-02, STD-04). A form
that CPython runs with a defined result is accepted unless TyPy cannot
compile it yet; style alone is no reason to reject one.

Up to this decision, section 6 of the SRS split the features 1.0 does not
give in two. One list was excluded with no plan: classes defined inside
functions, functions defined inside a block of a module, the `@` operator,
`...` as a value, complex numbers, the statements of a class body other
than annotations and methods, metaclasses, attributes added when the
program runs, `globals()`, `locals()` and `vars()`, values with no type,
`eval` and `exec`, and extension modules. The other was planned for after
1.0 with no release: `async` and `await`, exception groups, multiple
inheritance, `__del__`, threads, `from module import *`, and `enumerate`,
`zip` and `reversed` objects held as values. The checker refused some
excluded features as planned for after 1.0, and a class could define
`__matmul__` that no `@` could call.

Most of the excluded forms are deterministic, and an ahead-of-time
compiler can give them: they were costs not yet taken on, not limits.
Two are limits: running text built when the program runs, and loading a
module built against CPython's C API, each of which needs more than a
compiler of the program's own source.

## Options considered

1. **Keep 1.0 a typed subset, and give each later feature a requirement
   and a release.** The forms that fit the typed subset at little cost
   join 1.0; the others follow in 1.1, 1.2 and 2.0, the dynamic object
   model last; the two limits are open issues with their options.
2. **Widen 1.0 to every deterministic form.** 1.0 would wait for
   multiple inheritance, `async`, threads and the dynamic object model,
   each of which changes the object layout or the runtime.
3. **Keep the exclusions.** TyPy would stay a subset for good, against
   its rule that a deterministic form is accepted.

## Decision

Option 1, chosen by the project on 2026-11-27.

- 1.0 adds the `@` operator (EXP-25), `...` as a value (EXP-26), strings
  inside annotations (TYP-39) and functions defined in a block of a
  module (FUN-20), which fit the typed subset.
- 1.1 gives the rest of the static language: complex numbers (LEX-13),
  augmented assignment to a slice and recursive aliases (SMT-13,
  SMT-14), classes defined inside functions and blocks and the statements
  of a class body (CLS-54, CLS-55), `__del__` and the remaining special
  methods (CLS-56 to CLS-58), exception groups (EXC-21),
  `from module import *` (MOD-17), and `enumerate`, `zip` and `reversed`
  objects as values (LIB-45).
- 1.2 gives what changes the layout or the runtime: multiple inheritance
  and descriptors (CLS-59, CLS-60), `async` and `await` with `asyncio`
  (FUN-21) and threads (LIB-46), with `unittest` (LIB-49) and a language
  server (CLI-38).
- 2.0 gives the dynamic object model: `__getattr__` and its relatives,
  attributes added when the program runs, metaclasses and `type()` with
  three arguments (CLS-61 to CLS-63), `globals()`, `locals()` and
  `vars()` (LIB-47), values with no type held as `Any` (TYP-40), and
  `doctest` (LIB-48). How objects are laid out for it is OI-56.
- `eval`, `exec`, `compile` and `__import__` of text built when the
  program runs, and CPython extension modules, are OI-54 and OI-55, to be
  settled by 2.0.
- Three measures follow the progress: the share of a corpus of untyped
  Python TyPy compiles and runs alike (NFR-29), the share of the standard
  library it gives (NFR-30), and from 2.0 the share of CPython's
  regression suite it passes (NFR-31).

## Consequences

- Every feature of standard Python has a requirement with a release, or
  an open issue, in section 6 of the SRS; nothing is excluded for its
  cost.
- STD-04 holds until each release: a feature is rejected, never compiled
  with another meaning. A diagnostic of a feature with a release names
  it, as `scripts/check-planned-releases.py` checks.
- LEX-08, TYP-10 and CLS-02 describe the rejections TyPy gives until
  LEX-13, TYP-40 and CLS-62 replace them.
- The research note "values whose type is known late" remains the record
  of what each later feature costs; the ADR of each release decides how.
- A program written for TyPy stays valid Python that CPython runs alike,
  before and after each release.

## Related requirements

STD-02, STD-04, LEX-08, LEX-13, TYP-10, TYP-39, TYP-40, EXP-25, EXP-26,
SMT-13, SMT-14, FUN-20, FUN-21, CLS-02, CLS-54 to CLS-63, EXC-21, MOD-17,
LIB-45 to LIB-49, CLI-38, NFR-29 to NFR-31, OI-34, OI-43, OI-54, OI-55,
OI-56, ADR-0096.
