# ADR-0156: Pass the place of a call to a function that warns for its caller

## Status

Accepted

## Date

2026-11-28

## Context

`warnings.warn(message, category, stacklevel)` reports a warning at a
place: the file, the line, the module and the text of that line. With
`stacklevel=1`, the default, the place is the call of `warn`. With
`stacklevel=2` it is the call of the function that called `warn`, so a
library function that warns about how it is called points at the line of
the program that called it. The default filters show a
`DeprecationWarning` only when that place is in `__main__`, and the
`default` action shows a warning once for each place. CPython finds the
place by walking its frames when `warn` runs.

A TyPy program has no frames to walk. A traceback is built while an
exception unwinds, one entry for each function it leaves (ADR-0004), and
nothing records where a running function was called from.

## Options considered

1. Pass the place as a hidden argument. The compiler writes the place of
   each call that needs one as a constant string and passes it. A
   function that calls `warn` with `stacklevel=2` takes the place of its
   caller. No other call pays anything.
2. Keep a stack of call places for each thread, stored by every call and
   read by `warn`. Any stacklevel works, a computed one too, but every
   call pays a store, about 1 to 2 percent on code that calls often.
3. Keep frame pointers and a table from code addresses to lines, and walk
   the stack in `warn`. Any stacklevel, no cost on a call, but larger
   programs and frame pointers in every build.

## Decision

TyPy uses option 1 (LIB-38).

- **Places.** A place is the module's file, as a traceback writes it, the
  line, the module's name and the line's text without its indentation,
  joined with NUL characters into one `str` constant, which costs a call
  no more than an `int` and needs no table. The checker reads each
  module's source for the line's text.
- **Taking the caller's place.** A parameter of a standard library
  function whose default is `_typy.caller_place()` is not given that
  default: a call that leaves it out passes the place of the call, as a
  dataclass field's `default_factory` is called at each call (CLS-15).
  `warn` and `warn_explicit` take their caller's place this way.
- **`stacklevel=2`.** A function whose body calls `warn` with the
  constant `stacklevel=2` takes a hidden parameter of the same kind, the
  place of its call, which every call of it passes, and gives it to
  `warn`. `stacklevel=1` gives `warn` the place of its own call.
- **At module level**, `stacklevel=2` names no caller. The place is the
  one CPython reports for the program's Python floor: `sys`, line 1, for
  3.12, and `<sys>`, line 0, from 3.13.
- **Planned.** A `stacklevel` of 3 or more, one computed when the program
  runs, `skip_file_prefixes`, and a function that takes its caller's
  place read as a value, whose caller is not known when it is compiled,
  are E0201, planned for 1.0 (LIB-50).

## Consequences

- A warning names the place CPython names for `stacklevel` 1 and 2, so
  the default filters and the once-for-each-place registry act as
  CPython's do, and the output is CPython's apart from the file's path,
  which is relative to the main file's directory, as in a traceback
  (OI-20).
- A function that warns for its caller costs one more argument on each
  call; every other function is unchanged.
- A program holds the text of a line only where a call needs its place,
  so a program that never warns holds none.
- A library function that warns for a caller deeper than its own caller
  is written so the function the program calls warns with `stacklevel=2`.

## Related requirements

LIB-38, LIB-50
