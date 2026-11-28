# ADR-0161: Plan after 1.0 only what changes how code runs or objects are laid out

## Status

Accepted

## Date

2026-11-28

## Context

ADR-0153 gave every feature of standard Python that 1.0 does not give a
requirement and a release. The rest of the static language came in 1.1,
what changes the layout or the runtime in 1.2, and the dynamic object
model in 2.0. 1.0 is the first stable release, and the first that
operating system package managers carry. A typed program should meet a
refusal planned after 1.0 only for a feature that is large.

Every 1.x release keeps the layout of each object, the exception state,
the identity of type objects and the runtime's exported functions as 1.0
fixes them (ADR-0074). A feature that changes one of them comes in 1.0 or
in 2.0, never in between. The features ADR-0153 planned after 1.0 fall
into four groups:

- **Forms the compiler and the library give on 1.0's objects.** Complex
  numbers, augmented assignment to a slice, recursive type aliases, the
  statements of a class body, classes defined inside functions, `__del__`
  and the other special methods, classes derived from `dict` and `list`,
  descriptors, `args` and `kwargs` of a parameter specification as values,
  exception groups, `from module import *`, `enumerate`, `zip` and
  `reversed` objects as values, `unittest` and a language server. Each
  adds a checker rule, a lowering, a built-in object or a module; none
  moves an attribute of an existing object.
- **A new way of running code.** `async` and `await` with `asyncio` need
  coroutine objects and an event loop. Both are new objects, which leave
  the layouts of 1.0 as they are.
- **A new part of the runtime.** Threads in parallel need the object
  header of biased reference counts, which 1.0 already gives (MEM-12,
  ADR-0096), and locks in the runtime.
- **Another layout of objects.** A class with several bases needs the
  attributes of each base where that base's methods, compiled once, read
  them. The attributes of two bases cannot all sit where they sit in
  instances of each base alone. The dynamic object model, `__getattr__`, attributes
  added when the program runs, metaclasses and `vars()`, needs objects
  laid out for names known only when the program runs (OI-56).

## Options considered

1. **Keep ADR-0153's plan.** Twelve forms of the static language wait for
   1.1 and descriptors, `unittest` and a language server for 1.2, though
   none needs more than 1.0's objects. Several bases in 1.2 would change a
   layout that 1.x keeps.
2. **Plan for 1.0 every feature that fits 1.0's objects; plan after it
   the new ways of running code and the new runtime parts in 1.1, and
   every change of layout in 2.0.**
3. **Plan every feature for 1.0.** 1.0 would wait for coroutines, threads,
   several bases and the dynamic object model, and a stable release would
   be the last step of all.

## Decision

Option 2, chosen by the project on 2026-11-28.

- A feature waits for a release after 1.0 only when it needs a new way of
  running code, a new part of the runtime, or another layout of objects.
- 1.0 adds complex numbers (LEX-13), augmented assignment to a slice and
  recursive type aliases (SMT-13, SMT-14), the statements of a class body
  and classes defined inside functions and blocks (CLS-54, CLS-55),
  `__del__`, the other special methods and the rest of classes derived
  from `dict` and `list` (CLS-56 to CLS-58), descriptors (CLS-60), `args`
  and `kwargs` as values (GEN-20), exception groups (EXC-21),
  `from module import *` (MOD-17), `enumerate`, `zip` and `reversed`
  objects as values (LIB-45), `unittest` (LIB-49) and a language server
  (CLI-38), beside the forms ADR-0153 already planned for 1.0.
- 1.1 gives `async` and `await` with `asyncio` (FUN-21) and threads in
  parallel (LIB-46).
- 2.0 gives classes with several bases (CLS-59) with the dynamic object
  model (CLS-61 to CLS-63, LIB-47, TYP-40) and `doctest` (LIB-48). How a
  class with several bases lays out its instances is OI-57, and how
  objects take attributes added when the program runs is OI-56.
- `eval`, `exec` and CPython extension modules stay OI-54 and OI-55, to be
  settled by 2.0, and the three measures of progress stay NFR-29 to NFR-31.
- No requirement is planned for 1.2.

## Consequences

- 1.0 holds 61 requirements, where it held 46, and comes later for it.
  The releases before it, 0.13 to 0.15, keep their requirements.
- Each diagnostic of a moved feature names its new release, as
  `scripts/check-planned-releases.py` checks against the SRS.
- A class with several bases, common in Python as a mixin, waits for 2.0,
  a release later than ADR-0153 planned, so that a module built by 1.0
  links with every 1.x release.
- The rest of ADR-0153 holds. Every feature of standard Python has a
  requirement with a release, or an open issue, in section 6 of the SRS.
  A feature is refused until its release, never compiled with another
  meaning (STD-04).

## Related requirements

STD-04, LEX-13, SMT-13, SMT-14, CLS-54 to CLS-63, GEN-20, EXC-21, MOD-17,
FUN-21, LIB-45 to LIB-49, CLI-38, MEM-12, TYP-40, NFR-29 to NFR-31,
OI-54 to OI-57, ADR-0074, ADR-0096, ADR-0153.
